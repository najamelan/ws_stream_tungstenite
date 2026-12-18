use crate::{ import::*, tung_websocket::TungWebSocket, WsErr, WsEvent };


/// Takes a [`WebSocketStream`](async_tungstenite::WebSocketStream) and implements futures `AsyncRead`/`AsyncWrite`/`AsyncBufRead`.
///
/// Will always create an entire Websocket message from every write. Tungstenite buffers messages up to
/// `write_buffer_size` in their [`tungstenite::protocol::WebSocketConfig`]. If you want small messages to be sent out,
/// either make sure this buffer is small enough or flush the writer.
///
/// _Tungstenite_ returns an error when a message doesn't fit in its write buffer, `max_write_buffer_size`.
/// So a write sends at most as many bytes as fit, see [`WsStream::new`]. It also sends no more than
/// `max_message_size`. However you still must respect the `max_message_size` of the receiving end.
///
/// ## Errors
///
/// Errors returned directly are generally io errors from the underlying stream. Only fatal errors are returned in
/// band, so consider them fatal and drop the WsStream object.
///
/// Other errors are returned out of band through [_pharos_](https://crates.io/crates/pharos), as [`WsEvent::Error`].
/// On reading, eg. `AsyncRead::poll_read`:
/// - [`WsErr::ReceivedText`]: The remote sent a text message, which is not supported. The connection is closed
///   with close code 1003, and the close handshake is completed. Keep reading until the end of the stream (a read of
///   0 bytes).
/// - [`WsErr::Protocol`]: The remote violated the websocket protocol. We send a close frame with close code 1002
///   and the stream ends.
/// - [`WsErr::Tungstenite`] with a utf8 error: the remote sent a text message that isn't valid UTF-8. We send a close
///   frame with close code 1003 and the stream ends.
/// - [`WsErr::Tungstenite`] with a capacity error: the remote sent a message or frame bigger than `max_message_size`
///   or `max_frame_size`. We send a close frame with close code 1009 and the stream ends.
///
/// After a protocol, utf8 or capacity error, _async-tungstenite_ ends the stream, so the close handshake can't be
/// completed. It's safe to drop the connection when reading returns 0 bytes.
///
/// On writing, eg. `AsyncWrite::*` all errors are fatal.
///
/// When a Protocol error is encountered during writing, it indicates that either _ws_stream_tungstenite_ or _tungstenite_ have
/// a bug.
//
pub struct WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	inner      : IoStream< TungWebSocket<S>, Bytes > ,
	buffer_size: usize                               ,
}



impl<S> WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	/// Create a new WsStream.
	///
	/// A write sends at most one websocket message, so that it fits in the write buffer of _tungstenite_:
	/// [`max_write_buffer_size`](tungstenite::protocol::WebSocketConfig::max_write_buffer_size) minus
	/// [`write_buffer_size`](tungstenite::protocol::WebSocketConfig::write_buffer_size) and the frame header.
	/// It's also no bigger than [`max_message_size`](tungstenite::protocol::WebSocketConfig::max_message_size).
	//
	pub fn new( inner: ATungSocket<S> ) -> Self
	{
		// The biggest websocket frame header: 2 bytes, 8 for the payload length and 4 for the mask.
		//
		const MAX_HEADER: usize = 14;
		let c = inner.get_config();

		// Tungstenite only accepts a frame if it fits in the write buffer, together with what is still in there.
		// Before each send, at most write_buffer_size bytes are still in there.
		//
		let fits        = c.max_write_buffer_size.saturating_sub( c.write_buffer_size ).saturating_sub( MAX_HEADER );
		let buffer_size = std::cmp::min( fits, c.max_message_size.unwrap_or(usize::MAX) ).max(1);

		Self
		{
			buffer_size                                             ,
			inner      : IoStream::new( TungWebSocket::new(inner) ) ,
		}
	}
}



impl<S> fmt::Debug for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	fn fmt( &self, f: &mut fmt::Formatter<'_> ) -> fmt::Result
	{
		write!( f, "WsStream over Tungstenite" )
	}
}



impl<S> AsyncWrite for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	fn poll_write( mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8] ) -> Poll< io::Result<usize> >
	{
		let buffer_size = std::cmp::min( self.buffer_size, buf.len() );

		AsyncWrite::poll_write( Pin::new(&mut self.inner), cx, &buf[..buffer_size] )
	}



	fn poll_write_vectored( mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[IoSlice<'_>] )

		-> Poll< io::Result<usize> >
	{
		let mut take_size = 0;
		let mut seen_size = 0;
		let mut next      = 1;


		for (i, buf) in bufs.iter().enumerate()
		{
			let len = buf.len();

			seen_size += len;

			// If this buffer does not fit entirely
			//
			if take_size + len > self.buffer_size { break; }

			take_size += len;

			next = i + 1;
		}


		// There is no data at all. See tests/write_vectored.rs for the cases.
		//
		if seen_size == 0
		{
			return Poll::Ready( Ok(0) );
		}


		// If the first non-empty buffer is too big, let poll_write take the right amount out of it.
		// The buffers before it are empty.
		//
		if take_size == 0
		{
			let first = bufs.iter().find( |b| !b.is_empty() ).map_or( &[][..], |b| &b[..] );
			return AsyncWrite::poll_write( self, cx, first );
		}


		// If we can fill from multiple buffers, we don't try to split any buffer, just take buffers as long as they
		// fit entirely.
		//
		AsyncWrite::poll_write_vectored( Pin::new(&mut self.inner), cx, &bufs[0..next] )
	}



	fn poll_flush( mut self: Pin<&mut Self>, cx: &mut Context<'_> ) -> Poll< io::Result<()> >
	{
		AsyncWrite::poll_flush( Pin::new(&mut self.inner), cx )
	}


	fn poll_close( mut self: Pin<&mut Self>, cx: &mut Context<'_> ) -> Poll< io::Result<()> >
	{
		Pin::new( &mut self.inner ).poll_close(cx)
	}
}



#[ cfg( feature = "tokio_io" ) ]
#[ cfg_attr( nightly, doc(cfg( feature = "tokio_io" )) ) ]
//
impl<S> TokAsyncWrite for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	/// Will always flush the underlying socket. Will always create an entire Websocket message from every write,
	/// so call with a sufficiently large buffer if you have performance problems. Writes at most as many bytes
	/// as fit in one message, see [`WsStream::new`].
	//
	fn poll_write( mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8] ) -> Poll< io::Result<usize> >
	{
		let buffer_size = std::cmp::min( self.buffer_size, buf.len() );

		TokAsyncWrite::poll_write( Pin::new(&mut self.inner), cx, &buf[..buffer_size] )
	}


	fn poll_flush( mut self: Pin<&mut Self>, cx: &mut Context<'_> ) -> Poll< io::Result<()> >
	{
		TokAsyncWrite::poll_flush( Pin::new(&mut self.inner), cx )
	}


	fn poll_shutdown( mut self: Pin<&mut Self>, cx: &mut Context<'_> ) -> Poll< io::Result<()> >
	{
		Pin::new( &mut self.inner ).poll_close(cx)
	}
}



impl<S> AsyncRead for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	fn poll_read( mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8] ) -> Poll< io::Result<usize> >
	{
		AsyncRead::poll_read( Pin::new(&mut self.inner), cx, buf )
	}


	fn poll_read_vectored( mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &mut [IoSliceMut<'_>] )

		-> Poll< io::Result<usize> >
	{
		AsyncRead::poll_read_vectored( Pin::new(&mut self.inner), cx, bufs )
	}
}



#[ cfg( feature = "tokio_io" ) ]
#[ cfg_attr( nightly, doc(cfg( feature = "tokio_io" )) ) ]
//
impl<S> TokAsyncRead for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	fn poll_read( mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut tokio::io::ReadBuf<'_> )

		-> Poll< io::Result<()> >
	{
		TokAsyncRead::poll_read( Pin::new(&mut self.inner), cx, buf )
	}
}


impl<S> AsyncBufRead for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	fn poll_fill_buf( self: Pin<&mut Self>, cx: &mut Context<'_> ) -> Poll< io::Result<&[u8]> >
	{
		Pin::new( &mut self.get_mut().inner ).poll_fill_buf(cx)
	}


	fn consume( mut self: Pin<&mut Self>, amount: usize )
	{
		Pin::new( &mut self.inner ).consume( amount )
	}
}


impl<S> Observable<WsEvent> for WsStream<S> where S: AsyncRead + AsyncWrite + Send + Unpin
{
	type Error = WsErr;


	fn observe( &mut self, options: ObserveConfig<WsEvent> ) -> Result< Events<WsEvent>, Self::Error >
	{
		self.inner.observe( options )
	}
}
