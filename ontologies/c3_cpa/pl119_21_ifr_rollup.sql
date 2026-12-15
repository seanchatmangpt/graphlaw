-- =============================================================================
-- SQL-RDF IFR QUANTITATIVE AGGREGATION: PL 119-21 INTEGER-CENT ROLLUP
-- Output feeds ggen Software Lithography -> read-only [projection_seal] TOML
-- =============================================================================
WITH base AS (
    SELECT
        t.tx_uri,
        t.tax_year,
        t.taxpayer_kind,       -- INDIVIDUAL_ITEMIZER | INDIVIDUAL_NON_ITEMIZER | C_CORPORATION | INDIVIDUAL_IRA_70_5_PLUS | PASS_THROUGH
        t.filing_status,       -- MFJ | SINGLE | CORP | NA
        t.asset_class,         -- CASH_DIRECT_501C3 | NONCASH_APPRECIATED_PROPERTY | QCD_DIRECT_IRA_501C3
        CAST(t.base_income_cents AS BIGINT) AS base_income_cents,
        CAST(t.originated_cents  AS BIGINT) AS originated_cents,
        CAST(t.settled_cents     AS BIGINT) AS settled_cents,
        CAST(t.platform_fee_cents AS BIGINT) AS platform_fee_cents
    FROM rdf_c3_admitted_transfers t
),
computed AS (
    SELECT
        b.*,
        -- Exact integer-cent floor haircut (0.5% Individual AGI / 1% C-Corp / 0% QCD or Pass-Through)
        CASE
            WHEN b.taxpayer_kind = 'INDIVIDUAL_ITEMIZER'
                THEN (b.base_income_cents * 5) / 1000
            WHEN b.taxpayer_kind = 'C_CORPORATION'
                THEN (b.base_income_cents * 1) / 100
            ELSE 0
        END AS floor_haircut_cents,

        -- Exact integer-cent statutory ceiling (60% cash / 30% noncash / 10% C-Corp / QCD statutory cap)
        CASE
            WHEN b.taxpayer_kind = 'INDIVIDUAL_ITEMIZER' AND b.asset_class = 'CASH_DIRECT_501C3'
                THEN (b.base_income_cents * 60) / 100
            WHEN b.taxpayer_kind = 'INDIVIDUAL_ITEMIZER' AND b.asset_class = 'NONCASH_APPRECIATED_PROPERTY'
                THEN (b.base_income_cents * 30) / 100
            WHEN b.taxpayer_kind = 'C_CORPORATION'
                THEN (b.base_income_cents * 10) / 100
            WHEN b.taxpayer_kind = 'INDIVIDUAL_IRA_70_5_PLUS' AND b.tax_year = 2026
                THEN 11100000
            WHEN b.taxpayer_kind = 'INDIVIDUAL_IRA_70_5_PLUS' AND b.tax_year = 2027
                THEN 11400000
            WHEN b.taxpayer_kind = 'INDIVIDUAL_NON_ITEMIZER' AND b.filing_status = 'MFJ'
                THEN 200000
            WHEN b.taxpayer_kind = 'INDIVIDUAL_NON_ITEMIZER'
                THEN 100000
            ELSE b.originated_cents
        END AS statutory_ceiling_cents,

        -- PL 119-21 2/37 top-bracket itemized reduction indicator (2026 thresholds: $768,700 MFJ / $640,600 Single)
        CASE
            WHEN b.taxpayer_kind = 'INDIVIDUAL_ITEMIZER' AND b.filing_status = 'MFJ'    AND b.base_income_cents > 76870000 THEN 1
            WHEN b.taxpayer_kind = 'INDIVIDUAL_ITEMIZER' AND b.filing_status = 'SINGLE' AND b.base_income_cents > 64060000 THEN 1
            ELSE 0
        END AS top_bracket_2_37_flag
    FROM base b
)
SELECT
    c.tx_uri,
    c.tax_year,
    c.taxpayer_kind,
    c.originated_cents,
    c.settled_cents,
    c.platform_fee_cents,
    c.floor_haircut_cents,
    -- Post-floor gift capped by statutory ceiling
    CASE
        WHEN c.originated_cents <= c.floor_haircut_cents THEN 0
        WHEN (c.originated_cents - c.floor_haircut_cents) > c.statutory_ceiling_cents
            THEN c.statutory_ceiling_cents
        ELSE (c.originated_cents - c.floor_haircut_cents)
    END AS admissible_deduction_cents,
    -- 5-year carryforward applies to excess over statutory ceiling
    CASE
        WHEN c.taxpayer_kind = 'INDIVIDUAL_NON_ITEMIZER' THEN 0
        WHEN (c.originated_cents - c.floor_haircut_cents) > c.statutory_ceiling_cents
            THEN (c.originated_cents - c.statutory_ceiling_cents)
        ELSE 0
    END AS carryforward_cents,
    c.top_bracket_2_37_flag
FROM computed c;
