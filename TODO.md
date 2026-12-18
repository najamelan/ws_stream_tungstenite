# TODO

- let people choose the close code and reason when they close, also after splitting (eg. a close handle that
  wakes the reader). `close` sends 1000 since 0.16.0. https://github.com/najamelan/ws_stream_tungstenite/issues/6
- check crate template for changes.
- ci passes if uploading code coverage fails.
- busrt (crates.io) uses the tokio AsyncWrite with `max_write_buffer_size` set (buf_size * 2 in src/ipc.rs and
  src/broker.rs of busrt 0.5.8), so writes that didn't fit in the write buffer failed before 0.16.0. Check whether they reported
  errors or crashes about it, and tell them it's fixed. https://github.com/alttch/busrt
- The stack overflow fixed in 0.16.0 (commit 8d2b8d4, "Fix a stack overflow when the remote sends many pings")
  is in all published versions up to 0.15.0. After publishing 0.16.0:
  - release a 0.15.1 with only that fix, for users who can't move to async-tungstenite 0.35 yet.
  - report it to RustSec as an advisory, so `cargo audit` warns users of the old versions.
  - give the most exposed dependents a heads-up, rumqttd first: it's a broker that accepts connections from
    anyone. Others on crates.io: rumqttc, busrt, veilid-tools.
