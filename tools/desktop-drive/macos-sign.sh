#!/bin/sh
# Signs a binary with a stable, self-signed identity so macOS remembers its Accessibility and
# Screen Recording permissions across rebuilds (an ad-hoc signature changes with every build,
# and macOS then treats it as a new program). Creates the identity on first use, in its own
# keychain: ~/Library/Keychains/bevel-test.keychain-db. Not for distributing anything.
#
# usage: macos-sign.sh <binary>
set -eu

name="bevel test signing"
keychain="$HOME/Library/Keychains/bevel-test.keychain-db"
password="bevel-test"   # protects nothing of value; the keychain only holds this identity

if [ ! -f "$keychain" ]; then
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
        -keyout "$work/key.pem" -out "$work/cert.pem" -subj "/CN=$name" \
        -addext "keyUsage=critical,digitalSignature" \
        -addext "extendedKeyUsage=critical,codeSigning" 2>/dev/null
    openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
        -out "$work/identity.p12" -passout "pass:$password"
    security create-keychain -p "$password" "$keychain"
    security set-keychain-settings "$keychain"   # never lock on a timeout
    security unlock-keychain -p "$password" "$keychain"
    security import "$work/identity.p12" -k "$keychain" -P "$password" -T /usr/bin/codesign
    security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
    # codesign finds identities through the keychain search list.
    # shellcheck disable=SC2046
    security list-keychains -d user -s $(security list-keychains -d user | tr -d '"') "$keychain"
    echo "created the signing identity \"$name\" in $keychain"
fi

security unlock-keychain -p "$password" "$keychain"
codesign --force --sign "$name" --keychain "$keychain" --identifier dev.bevel.desktop-drive "$1"
