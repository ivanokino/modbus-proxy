all:
	cargo build --release
	cp target/release/proxy ./proxy
	cp target/release/client ./client
	gcc -O2 -o server src/testing_env/server.c

clean:
	rm -f proxy client server
	
dev:
	cargo build
	cp target/debug/proxy ./proxy
	cp target/debug/client ./client
	gcc -o server src/testing_env/server.c
