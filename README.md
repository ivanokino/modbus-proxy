# Modbus TCP Proxy
 
Simple Modbus TCP proxy in Rust with a TUI: shows requests and can block them by function code or client IP.
 
## Build
 
Needs a Rust toolchain, gcc with glibc and make.
 
```bash
make          # release build
make dev      # debug build
make clean    # remove the binaries
```
## Run
 
You need a Modbus TCP server (or use bundled `./server` for testing)
 
```bash
./proxy
./proxy -p 9090 -s 127.0.0.1:8081 -t 5
```
 
All flags are optional:
 
| Flag | Description | Default |
|------|-------------|---------|
| `-p`, `--port <PORT>` | Port the proxy listens on | 8080 |
| `-s`, `--server <IP:PORT>` | Backend server address | 127.0.0.1:8081 |
| `-t`, `--timeout <SECONDS>` | Timeout for reading a packet body | 3 |
| `-m`, `--meta` | Listen on `0.0.0.0` instead of `127.0.0.1` | off |
 
Invalid flag values are silently replaced with the default. The proxy connects to the backend once at startup and exits if it is not reachable.
 
## Behavior
 
Each request is read as an MBAP header plus body, and checked: protocol id is 0, the length field matches the real size, the frame is at most 260 bytes. The backend's reply is checked the same way.
 
Invalid requests, blocked requests and bad backend replies are not answered and the client connection is closed
 
The timeout applies to reading the body after the header has arrived (client and backend). Idle connections are not timed out. All clients share one backend connection, so requests go through one at a time.
 
## TUI
| Key | Action |
|-----|--------|
| `Tab` | Switch between function code and IP input |
| `Enter` | Add the typed value to the filter |
| `x` | Clear the selected filter |
| `s` | Toggle autoscroll |
| `Up`/`Down` | Navigate the log table |
| `Esc` | Close the TUI |
 
## Testing

```bash
./server    # terminal 1
./proxy     # terminal 2
./client    # terminal 3
```
 
non-default ports example: 
 
```bash
./server -p 9424
./proxy -s 127.0.0.1:9424 -p 9005
./client -p 9005 -i 500
```
