/* Link-only test definitions; never execute these as a libc implementation. */
int memfd_create(void) { return 0; }
int cargo_libc_absent_fixture(void) { return 0; }
int getpid(void) { return 0; }
