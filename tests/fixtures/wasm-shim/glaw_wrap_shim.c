/* SQLRDF-27 fcntl ABI bridge (linker --wrap variant, sole __wrap provider).
 * (+ --wrap=fcntl, GL28-13: the definition is __wrap_fcntl so rust-lld's
 * --wrap=fcntl resolves libc.a's fcntl through it without a duplicate symbol.) */
#include <errno.h>
#include <stdarg.h>

extern int __real_open(const char *path, int flags, ...);
extern int __real_openat(int dirfd, const char *path, int flags, ...);

static int wasi_fcntl_translate(int flags) {
    int out;
    switch (flags & 3) {
    case 1:  out = 0x10000000; break; /* O_WRONLY */
    case 2:  out = 0x0C000000; break; /* O_RDWR   */
    default: out = 0x04000000; break; /* O_RDONLY */
    }
    if (flags & 0100)    out |= 0x1000;
    if (flags & 0200)    out |= 0x4000;
    if (flags & 01000)   out |= 0x8000;
    if (flags & 0200000) out |= 0x2000;
    if (flags & 0400000) out |= 0x01000000;
    if (flags & 02000)   out |= 0x0001;
    return out;
}

int __wrap_open(const char *path, int flags, ...) {
    unsigned int mode = 0;
    if (flags & 0100) {
        va_list ap; va_start(ap, flags);
        mode = (unsigned int)va_arg(ap, unsigned int);
        va_end(ap);
    }
    return __real_open(path, wasi_fcntl_translate(flags), mode);
}

int __wrap_openat(int dirfd, const char *path, int flags, ...) {
    unsigned int mode = 0;
    if (flags & 0100) {
        va_list ap; va_start(ap, flags);
        mode = (unsigned int)va_arg(ap, unsigned int);
        va_end(ap);
    }
    return __real_openat(dirfd, path, wasi_fcntl_translate(flags), mode);
}

/* DuckDB locks egress targets via fcntl(F_SETLK/F_SETLKW) — wasi-libc's
   fcntl is ENOSYS for lock commands (SQLRDF-27 observed as "Could not set
   lock ... Invalid argument"). Single-writer egress: report success on lock
   ops, defer everything else to the real fcntl. flock likewise. */
#include <fcntl.h>

extern int __real_fcntl(int fd, int cmd, ...);

int __wrap_fcntl(int fd, int cmd, ...) {
    /* R1-01: a va_list must never be passed as a variadic argument (UB); fcntl has no
       v-variant, so dispatch by cmd and extract only the argument type each command uses. */
    switch (cmd) {
    case F_SETLK:
    case F_SETLKW:
        return 0;
    case F_GETLK: {
        va_list ap; va_start(ap, cmd);
        struct flock *l = va_arg(ap, struct flock *);
        va_end(ap);
        if (l) l->l_type = F_UNLCK;
        return 0;
    }
    case F_GETFD:
    case F_GETFL:
        return __real_fcntl(fd, cmd);
    case F_DUPFD:
#ifdef F_DUPFD_CLOEXEC
    case F_DUPFD_CLOEXEC:
#endif
    case F_SETFD:
    case F_SETFL: {
        va_list ap; va_start(ap, cmd);
        int arg = va_arg(ap, int);
        va_end(ap);
        return __real_fcntl(fd, cmd, arg);
    }
    default:
        errno = EINVAL;
        return -1;
    }
}

int flock(int fd, int operation) { (void)fd; (void)operation; return 0; }
