-- Direct Mapping fixture (PRD-7).
CREATE TABLE customer (
    id INTEGER PRIMARY KEY,
    name VARCHAR NOT NULL,
    balance DECIMAL(10,2),
    active BOOLEAN
);
CREATE TABLE orders (
    order_id INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL REFERENCES customer(id),
    placed DATE,
    note VARCHAR
);
