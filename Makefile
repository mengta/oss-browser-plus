NAME=oss-browser-plus
VERSION=2.0.0
.PHONY: build dev test lint pack clean

build:
	npm run build

dev:
	npm run dev

test:
	npm run test:renderer

lint:
	npm run lint:ci

pack: build
	cd src-tauri && cargo build -p app --release
	node tools/pack-tauri.mjs --exe=src-tauri/target/release/app.exe --target=win32-x64

clean:
	rm -rf dist releases src-tauri/target