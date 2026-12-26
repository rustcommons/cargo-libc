# E04 ELF fixtures

`tests/symbol_evidence.rs` compiles these sources with the host C compiler and
linker into real x86-64 ELF DSOs. They are link-only fixtures and are never run.
The artificial provider records SONAME `libc.so.6` and exports a real newer glibc
interface (`memfd_create@GLIBC_2.27`), a real old interface
(`getpid@GLIBC_2.2.5`), and an invented interface absent from the public ABI
(`cargo_libc_absent_fixture@GLIBC_2.2.5`). This tests recorded requirements against
bundled ABI-list evidence, without requiring a particular host glibc version.

Tests also remove section headers from a copy and remove dynamic hash metadata
from another copy. The first must retain evidence; the second must report an
unknown inventory, preserving the independent version-node result. No generated
binary is committed or used as a runtime library.
