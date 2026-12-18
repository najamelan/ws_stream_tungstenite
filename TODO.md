# TODO

- implement into_inner so people can send a manual websocket message like close with status. https://github.com/najamelan/ws_stream_tungstenite/issues/6
- check crate template for changes.
- ci passes if uploading code coverage fails.
- busrt (crates.io) uses the tokio AsyncWrite with `max_write_buffer_size` set (buf_size * 2 in src/ipc.rs and
  src/broker.rs of busrt 0.5.8), so writes that didn't fit in the write buffer failed before 0.16.0. Check whether they reported
  errors or crashes about it, and tell them it's fixed. https://github.com/alttch/busrt
