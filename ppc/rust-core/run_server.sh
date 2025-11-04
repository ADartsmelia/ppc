#!/bin/bash
cd "$(dirname "$0")"
pkill -f web_streaming_server 2>/dev/null
sleep 1
echo "Starting server with file: $1"
./target/release/examples/web_streaming_server "$1" 2>&1

