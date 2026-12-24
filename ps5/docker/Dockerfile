# The PS5 build tools, for any machine with Docker (ARM too: everything here cross-compiles).
# The payload SDK is not in the image: mount it at /sdk.
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev make clang-18 lld-18 llvm-18 file gawk && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/rust/rustup CARGO_HOME=/rust/cargo PS5_PAYLOAD_SDK=/sdk LLVM_CONFIG=/usr/lib/llvm-18/bin/llvm-config
ENV PATH=/rust/cargo/bin:/usr/lib/llvm-18/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.98.1 -c rust-src \
 && fs=$(rustc --print sysroot)/lib/rustlib/src/rust/library/std/src/sys/fs/unix.rs \
 && sed -i 's/d_ino: (\*entry_ptr)\.d_fileno,/d_ino: (*entry_ptr).d_fileno as u64,/' "$fs" && grep -q 'd_fileno as u64,' "$fs" \
 && chmod -R a+rwX /rust
