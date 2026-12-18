// Verify poll_write_vectored for the cases in the TODO in ws_stream.rs:
//
// ✔ 1 buffer, empty
// ✔ 1 buffer, smaller than buffer_size
// ✔ 1 buffer, too big
// ✔ several buffers, some early ones are empty
// ✔ several buffers, first one is smaller than buffer_size
// ✔ several buffers, empty ones first and then one that is too big
//
// A write sends at most max_write_buffer_size - write_buffer_size - 14 (the biggest frame header) bytes,
// here 100 - 0 - 14 = 86.
//
use
{
	async_tungstenite     :: { WebSocketStream                                               } ,
	futures               :: { executor::block_on, future::join, AsyncReadExt, AsyncWriteExt } ,
	futures_ringbuf       :: { Endpoint                                                      } ,
	std::io               :: { IoSlice                                                       } ,
	tungstenite::protocol :: { Role, WebSocketConfig                                         } ,
	ws_stream_tungstenite :: { *                                                             } ,
};


const MAX_WRITE: usize = 100;
const CHUNK    : usize = MAX_WRITE - 14;


#[ test ]
//
fn write_vectored()
{
	let (sc, cs) = Endpoint::pair( 10_000, 10_000 ) ;
	let small    = [ 1u8; 10         ]              ;
	let big      = [ 2u8; CHUNK + 50 ]              ;

	// For each write: the buffers and how much should be written.
	//
	let cases: Vec<( Vec<&[u8]>, usize )> = vec!
	[
		( vec![ &[]                  ], 0     ) ,
		( vec![ &small               ], 10    ) ,
		( vec![ &big                 ], CHUNK ) ,
		( vec![ &[]   , &[], &small  ], 10    ) ,
		( vec![ &small, &small, &big ], 20    ) ,
		( vec![ &[]   , &[], &big    ], CHUNK ) ,
	];
	let expected: Vec<u8> = cases.iter().flat_map( |(bufs, n)| bufs.concat().into_iter().take( *n ) ).collect();


	let server = async
	{
		let mut conf = WebSocketConfig::default();

		conf.write_buffer_size     = 0;
		conf.max_write_buffer_size = MAX_WRITE;

		let mut ws = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, Some(conf)).await );


		for ( i, (bufs, n) ) in cases.iter().enumerate()
		{
			let slices: Vec< IoSlice<'_> > = bufs.iter().map( |b| IoSlice::new(b) ).collect();


			let written =

				ws.write_vectored( &slices ).await.unwrap_or_else( |e| panic!( "write_vectored, case {i}: {e:?}" ) );


			assert_eq!
			(
				written                                          ,
				*n                                               ,
				"case {i}, buffer lengths: {:?}"                 ,
				bufs.iter().map(|b| b.len()).collect::<Vec<_>>() ,
			);
		}


		ws.close().await.expect( "close" );

		// Drive the close handshake.
		//
		let mut rest = Vec::new();

		ws.read_to_end( &mut rest ).await.expect( "read to end" );
	};


	let client = async
	{
		let mut ws       = WsStream::new( WebSocketStream::from_raw_socket(cs, Role::Client, None).await );
		let mut received = Vec::new();

		ws.read_to_end( &mut received ).await.expect( "read to end" );

		assert_eq!( received, expected );
	};


	block_on( join(server, client) );
}



// The tokio AsyncWrite impl also splits writes that don't fit in one message.
//
#[ cfg( feature = "tokio_io" ) ]
#[ test ]
//
fn tokio_write_big()
{
	let (sc, cs) = Endpoint::pair( 10_000, 10_000 );
	let big      = [2u8; CHUNK + 50];


	let server = async
	{
		let mut conf = WebSocketConfig::default();

		conf.write_buffer_size     = 0;
		conf.max_write_buffer_size = MAX_WRITE;

		let mut ws      = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, Some(conf)).await );
		let     written = tokio::io::AsyncWriteExt::write( &mut ws, &big ).await.expect( "write" );

		assert_eq!( written, CHUNK );

		AsyncWriteExt::close( &mut ws ).await.expect( "close" );

		let mut rest = Vec::new();

		ws.read_to_end( &mut rest ).await.expect( "read to end" );
	};


	let client = async
	{
		let mut ws       = WsStream::new( WebSocketStream::from_raw_socket(cs, Role::Client, None).await );
		let mut received = Vec::new();

		ws.read_to_end( &mut received ).await.expect( "read to end" );

		assert_eq!( received, big[..CHUNK] );
	};


	block_on( join(server, client) );
}
