// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
/* Shim for the Rust i686-pc-windows-gnu link with llvm-mingw (step 10).
   rsbegin.o asks for the libgcc frame registration; llvm-mingw has none for 32-bit.
   No-op: stack unwinding does not run, so a panic in our code aborts the process
   (documented in the report; our code is small and catch_unwind is only a seat belt). */
void __register_frame_info(const void *begin, void *object) { (void)begin; (void)object; }
void *__deregister_frame_info(const void *begin) { (void)begin; return 0; }
