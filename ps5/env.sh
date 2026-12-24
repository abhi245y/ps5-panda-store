# Source on build-server. Rust lives only in this folder; the system Rust is not touched.
export RUSTUP_HOME=/srv/ps5-pandamart/rust/rustup CARGO_HOME=/srv/ps5-pandamart/rust/cargo
. /srv/ps5-sdk/env.sh
export PATH=$CARGO_HOME/bin:$PATH
