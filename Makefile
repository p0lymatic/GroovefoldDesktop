PREFIX ?= /usr/local
APP := io.github.p0lymatic.Groovefold

.PHONY: build install
build:
	cargo build --release --locked

install: build
	install -Dm755 target/release/groovefold-desktop "$(DESTDIR)$(PREFIX)/bin/groovefold-desktop"
	install -Dm644 packaging/$(APP).desktop "$(DESTDIR)$(PREFIX)/share/applications/$(APP).desktop"
	install -Dm644 design/icons/monogram/groovefold.svg "$(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(APP).svg"
	install -Dm644 design/icons/monogram/groovefold-symbolic.svg "$(DESTDIR)$(PREFIX)/share/icons/hicolor/symbolic/apps/$(APP)-symbolic.svg"
