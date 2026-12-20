#!/usr/bin/env bash
# Bible Speed Reader — release key ceremony (docs/SIGNING.md §1 and §2).
#
# Run it YOURSELF in a normal terminal, from the build-files directory:
#     bash tools/key-ceremony.sh
# Passphrases are typed into hidden prompts and the paper key is shown only on your screen.
# Don't run it through an assistant, a logged session or screen recording.
#
# Each step is skipped if it's already done, so you can stop and re-run it safely.
# Nothing is uploaded or published.
set -euo pipefail

cd "$(dirname "$0")/.."
BSR=rust/target/release/bsr
KEYTOOL=${KEYTOOL:-$(command -v keytool || ls "$HOME"/.local/jdk/*/bin/keytool 2>/dev/null | head -1 || true)}
PUB=keys/publisher.bsrkey
JKS=keys/bible-speed-reader-release.jks
DEV_FP=1edc-328d-7d40-84f2
NAME="Bible Speed Reader"

bold() { printf '\n\033[1m== %s ==\033[0m\n' "$*"; }
pause() { read -r -p "${1:-Press Enter to continue…} " _; }
wipe_screen() { clear; printf '\033[3J'; }   # also clears scrollback in most terminals

[[ -x $BSR ]] || { echo "Build the CLI first: (cd rust && cargo build --release -p bsr)"; exit 1; }
[[ -t 0 && -t 1 ]] || { echo "Run this in an interactive terminal."; exit 1; }
umask 077
mkdir -p keys

bold "0. Before you start"
cat <<EOF
You'll need:
  • a passphrase of six random words (diceware). Write it down; it is NOT the paper key.
  • paper and pen for the paper key (two copies)
  • later: two USB drives for the encrypted backups
bsr binary: $(sha256sum "$BSR" | cut -c1-64)
EOF
if ip route show default 2>/dev/null | grep -q .; then
  cat <<EOF

⚠  This machine is ONLINE. docs/SIGNING.md recommends an offline machine (e.g. Tails with
   networking off). Doing it here is weaker: malware on this machine could copy the key while
   it's unlocked. You can unplug the network now and continue.
EOF
  read -r -p "Type ONLINE-OK to continue on this machine, anything else to stop: " ans
  [[ $ans == ONLINE-OK ]] || exit 1
fi

bold "1. Publisher key (signs the Bible texts)"
if [[ -e $PUB ]]; then
  echo "$PUB already exists, keeping it."
else
  "$BSR" key new --out "$PUB" --name "$NAME"
fi
FP=$("$BSR" key info "$PUB" | awk '/^Fingerprint:/ {print $2}')
echo "Publisher fingerprint: $FP"

bold "2. Paper key"
if [[ -e keys/.paper-key-confirmed-$FP ]]; then
  echo "Paper key already written and checked."
else
  echo "The paper key is about to appear. Copy it by hand TWICE, on two sheets."
  echo "Label each with the fingerprint ($FP) and today's date."
  pause
  "$BSR" key backup "$PUB"
  pause "Press Enter when BOTH copies are written. The screen will be cleared…"
  wipe_screen
  echo "Now check your handwriting: type the paper key from one of your sheets."
  until "$BSR" key check-paper "$PUB"; do
    echo "Doesn't match. Check your copy (O/0 and I/1/L are interchangeable) and try again, or Ctrl-C."
  done
  : > "keys/.paper-key-confirmed-$FP"
fi

bold "3. Android release keystore (signs APK updates)"
if [[ -e $JKS ]]; then
  echo "$JKS already exists, keeping it."
elif [[ -z $KEYTOOL ]]; then
  echo "keytool (JDK) not found: skipping. Set KEYTOOL=/path/to/keytool and re-run."
else
  echo "Choose a store password (a different strong passphrase). keytool asks for it twice."
  "$KEYTOOL" -genkeypair -keystore "$JKS" -storetype PKCS12 -alias bsr \
    -keyalg EC -groupname secp256r1 -validity 10000 -dname "CN=$NAME"
fi
APK_FP=""
if [[ -e $JKS && -n $KEYTOOL ]]; then
  echo "Enter the store password once more to read the certificate fingerprint:"
  APK_FP=$("$KEYTOOL" -list -v -keystore "$JKS" -alias bsr | awk '/SHA256:/ {print $2; exit}')
  echo "APK certificate SHA-256: $APK_FP"
fi

bold "4. Trust the new key, retire the development key"
if "$BSR" trust list | grep -q "^$FP "; then echo "Already trusted."; else "$BSR" trust add --key "$PUB" --name "$NAME"; fi
if "$BSR" trust list | grep -q "^$DEV_FP "; then "$BSR" trust remove "$DEV_FP"; fi
"$BSR" trust list

bold "5. Re-sign the library"
if [[ ! -d keys/library-dev-signed ]]; then cp -r app/library keys/library-dev-signed; fi
"$BSR" resign app/library --key "$PUB"
fail=0
for f in app/library/*.bsr; do "$BSR" verify "$f" | grep -q "$FP" && echo "✓ $f" || { echo "✗ $f"; fail=1; }; done
[[ $fail == 0 ]] || { echo "Some packages didn't verify. Originals are in keys/library-dev-signed/."; exit 1; }

cat > keys/FINGERPRINTS.txt <<EOF
Bible Speed Reader — public fingerprints (safe to publish)
Created: $(date -u +%F)
Publisher key (Ed25519):        $FP
Android APK certificate SHA-256: ${APK_FP:-not created}
EOF

wipe_screen
bold "Done"
cat keys/FINGERPRINTS.txt
cat <<EOF

Still to do by hand:
  1. Copy $PUB and $JKS to TWO USB drives; keep them apart from the paper keys.
  2. Store the paper copies in two places; store the passphrases separately.
  3. Re-sign the Bible packages with the new key (docs/SIGNING.md §1) and rebuild.
Nothing has been uploaded or published.
EOF
