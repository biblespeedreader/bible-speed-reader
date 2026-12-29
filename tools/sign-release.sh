#!/usr/bin/env bash
# Sign a release in one sitting: each passphrase is asked once, every file is checked after signing.
#
#   tools/sign-release.sh release                 APKs, then rebuild the sites, then the download list
#   tools/sign-release.sh apks                    sign this version's dist/*-unsigned.apk
#   tools/sign-release.sh site                    rebuild the three sites (no passphrase)
#   tools/sign-release.sh sums                    sign the download list, copy the signature to all sites
#   tools/sign-release.sh bibles DIR ID...        sign data/ID.json into DIR/ID.bsr and list it in DIR/index.json
#                                                 (DIR: app/library, or library-reserved to hold them back)
#   tools/sign-release.sh check                   verify everything already signed, no passphrase
#
# Options (before the step): --dry-run  show what would be signed, ask nothing
#                            --force    sign again even if a valid signed file is already there
#
# Passphrases are read without echo and kept only in this script's memory. They reach the signing
# tools through an environment variable set for that one command (apksigner --ks-pass env:, and the
# BSR_KEY_PASSPHRASE that bsr honours), never as arguments. If BSR_KS_PASS / BSR_KEY_PASSPHRASE are
# already set they are used instead of asking (for testing with throw-away keys).
#
# Voice packs (.bsv) aren't signed: the app checks them against the checksums built into it.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $- == *x* ]] && { echo "Don't run this with tracing (bash -x): it would print the passphrases." >&2; exit 1; }

# ---- What a correct signature looks like (change only after a key rotation, see docs/SIGNING.md) ----
APK_CERT=d6af48a0b463cad63af927c64469d544d5aaa2b03e98ae31ac2880c533db44ee   # Android release certificate, SHA-256
PUBLISHER_FP=ce59-9c5a-52fd-422c                                             # publisher key (Bibles, download list)

KEYSTORE=${KEYSTORE:-keys/bible-speed-reader-release.jks}; KS_ALIAS=bsr
PUBKEY=${PUBKEY:-keys/publisher.bsrkey}
BSR=rust/target/release/bsr
DIST=${DIST:-dist}
SITES=("$DIST/site" "$DIST/site-i2p" "$DIST/site-web")
APKSIGNER=${APKSIGNER:-$(ls -d "$HOME"/Android/Sdk/build-tools/*/apksigner 2>/dev/null | sort -V | tail -1)}
VERSION=$(sed -nE 's/^  "version": "([0-9]+\.[0-9]+\.[0-9]+)",$/\1/p' rust/crates/bsr-app/tauri.conf.json)

DRY=0; FORCE=0
while [[ ${1:-} == --* ]]; do
  case $1 in --dry-run) DRY=1 ;; --force) FORCE=1 ;; *) echo "Unknown option $1" >&2; exit 2 ;; esac; shift
done
STEP=${1:-}; shift || true
[[ -n $STEP ]] || { sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }

TMP=$(mktemp -d); KS_PASS=${BSR_KS_PASS:-}; KEY_PASS=${BSR_KEY_PASSPHRASE:-}
unset BSR_KS_PASS BSR_KEY_PASSPHRASE
trap 'rm -rf "$TMP"; KS_PASS=; KEY_PASS=' EXIT

done_list=(); problems=()
ok()   { printf '  \e[32m✓\e[0m %s\n' "$*"; done_list+=("$*"); }
bad()  { printf '  \e[31m✗ %s\e[0m\n' "$*" >&2; problems+=("$*"); }
die()  { printf '\e[31m%s\e[0m\n' "$*" >&2; exit 1; }
head_() { printf '\n\e[1m%s\e[0m\n' "$*"; }

need() { [[ -x $1 || -f $1 ]] || die "$2"; }
need "$BSR" "$BSR is missing: build it with  (cd rust && cargo build --release -p bsr)"

# ---- Checks shared by signing and `check` ----
apk_cert() { "$APKSIGNER" verify --print-certs "$1" 2>/dev/null | sed -nE 's/^Signer #1 certificate SHA-256 digest: ([0-9a-f]+)$/\1/p'; }
apk_good() { [[ -f $1 && $(apk_cert "$1") == "$APK_CERT" ]]; }
bsr_good() { "$BSR" verify "$1" 2>/dev/null | grep -q "^OK .*signed by .*($PUBLISHER_FP)"; }
sums_good() { [[ -f $1.sig ]] && "$BSR" verify-sums "$1" >/dev/null 2>&1; }

# ---- Passphrases: asked once, tested before any work ----
ask_keystore() {
  need "$APKSIGNER" "apksigner not found: set APKSIGNER=/path/to/build-tools/VERSION/apksigner"
  need "$KEYSTORE" "Android keystore not found: $KEYSTORE"
  # Two tries: a typo gets a second chance (publisher, 2026-12-28).
  local try asked=0
  for try in 1 2; do
    [[ -n $KS_PASS ]] || { read -rsp "Android keystore password: " KS_PASS; echo; asked=1; }
    command -v keytool >/dev/null || return 0
    BSR_KS_PASS=$KS_PASS keytool -list -keystore "$KEYSTORE" -alias "$KS_ALIAS" -storepass:env BSR_KS_PASS >/dev/null 2>&1 && return 0
    KS_PASS=
    (( asked && try == 1 )) && { echo "  That keystore password didn't open it. Try again (last try):"; continue; }
    break
  done
  die "That keystore password didn't open $KEYSTORE (alias $KS_ALIAS). Nothing was signed."
}
ask_publisher() {
  need "$PUBKEY" "Publisher key not found: $PUBKEY"
  local fp; fp=$("$BSR" key info "$PUBKEY" | awk '/^Fingerprint:/{print $2}')
  [[ $fp == "$PUBLISHER_FP" ]] || die "$PUBKEY is key $fp, not the publisher key $PUBLISHER_FP. Nothing was signed."
  # Test it by signing a throw-away list in a temp folder. Two tries (publisher, 2026-12-28).
  local try asked=0
  for try in 1 2; do
    [[ -n $KEY_PASS ]] || { read -rsp "Publisher key passphrase ($PUBLISHER_FP): " KEY_PASS; echo; asked=1; }
    printf '%064d  test\n' 0 > "$TMP/SHA256SUMS"
    if BSR_KEY_PASSPHRASE=$KEY_PASS "$BSR" sign-sums "$TMP/SHA256SUMS" --key "$PUBKEY" >/dev/null 2>&1; then
      rm -f "$TMP"/SHA256SUMS*; return 0
    fi
    rm -f "$TMP"/SHA256SUMS*; KEY_PASS=
    (( asked && try == 1 )) && { echo "  That passphrase didn't open the key. Try again (last try):"; continue; }
    break
  done
  die "That passphrase didn't open $PUBKEY. Nothing was signed."
}

# ---- Steps ----
# The Lite editions have discreet names (speed-reader-lite-REGION-V-ABI), and the same signing key.
unsigned_apks() { ls "$DIST"/bible-speed-reader-"$VERSION"-*-unsigned.apk "$DIST"/speed-reader-lite-*-"$VERSION"-*-unsigned.apk 2>/dev/null || true; }

step_apks() {
  head_ "Android apps ($VERSION)"
  local list; list=$(unsigned_apks); [[ -n $list ]] || { bad "no $DIST/bible-speed-reader-$VERSION-*-unsigned.apk to sign"; return; }
  local u out
  for u in $list; do
    out=${u%-unsigned.apk}.apk
    if (( !FORCE )) && [[ $out -nt $u ]] && apk_good "$out"; then ok "$(basename "$out") already signed"; continue; fi
    if (( DRY )); then echo "  would sign $(basename "$u") → $(basename "$out")"; continue; fi
    BSR_KS_PASS=$KS_PASS "$APKSIGNER" sign --ks "$KEYSTORE" --ks-key-alias "$KS_ALIAS" --ks-pass env:BSR_KS_PASS \
      --out "$TMP/signed.apk" "$u" 2>"$TMP/err" || { bad "$(basename "$u"): $(tail -1 "$TMP/err")"; continue; }
    if apk_good "$TMP/signed.apk"; then mv -f "$TMP/signed.apk" "$out"; rm -f "$TMP/signed.apk.idsig"; ok "$(basename "$out")"
    else bad "$(basename "$u"): signed, but not with certificate ${APK_CERT:0:8}… (left unchanged)"; fi
  done
}

step_site() {
  head_ "Websites"
  if (( DRY )); then echo "  would run tools/build-site.py"; return; fi
  python3 -I tools/build-site.py | tee "$TMP/site.log" | grep -vE '^\s*$' | tail -4
  if grep -q "DRAFT ONLY" "$TMP/site.log"; then bad "sites built as a DRAFT only (see above); the download list was not signed"; return 1; fi
  ok "sites built: ${SITES[*]}"
}

step_sums() {
  head_ "Download list"
  local main=${SITES[0]}/files/SHA256SUMS s
  [[ -f $main ]] || { bad "$main is missing: build the sites first"; return; }
  if (( !FORCE )) && sums_good "$main"; then ok "download list already signed"
  elif (( DRY )); then echo "  would sign $main"; return
  else
    BSR_KEY_PASSPHRASE=$KEY_PASS "$BSR" sign-sums "$main" --key "$PUBKEY" --force >/dev/null 2>"$TMP/err" \
      || { bad "sign-sums: $(tail -1 "$TMP/err")"; return; }
    sums_good "$main" && ok "signed $(wc -l < "$main") entries in $main" || { bad "the new signature doesn't verify"; return; }
  fi
  for s in "${SITES[@]:1}"; do
    [[ -d $s/files ]] || continue
    if cmp -s "$main" "$s/files/SHA256SUMS"; then cp -f "$main.sig" "$s/files/SHA256SUMS.sig"; sums_good "$s/files/SHA256SUMS" && ok "signature copied to $s" || bad "$s: signature doesn't verify"
    else bad "$s/files/SHA256SUMS differs from $main: rebuild the sites"; fi
  done
  # The check visitors run, with plain OpenSSL.
  if command -v openssl >/dev/null && [[ -f ${SITES[0]}/files/publisher.pem ]]; then
    openssl pkeyutl -verify -pubin -inkey "${SITES[0]}/files/publisher.pem" -rawin -in "$main" -sigfile "$main.sig" >/dev/null 2>&1 \
      && ok "OpenSSL agrees" || bad "OpenSSL could not verify the download list"
  fi
}

step_bibles() {
  local dir=${1:-}; shift || true
  [[ -n $dir && $# -gt 0 ]] || die "usage: tools/sign-release.sh bibles DIR ID...   e.g.  bibles library-reserved blivre hinirv"
  mkdir -p "$dir"; head_ "Bibles → $dir ($# to sign)"
  local id out listed
  for id in "$@"; do
    out=$dir/$id.bsr
    [[ -f data/$id.json ]] || { bad "data/$id.json is missing"; continue; }
    if (( !FORCE )) && [[ $out -nt data/$id.json ]] && bsr_good "$out"; then ok "$id already signed"; continue; fi
    if (( DRY )); then echo "  would sign data/$id.json → $out"; continue; fi
    # --library only for new entries: it moves an existing entry to the end of the list.
    listed=0; grep -q "\"file\": \"$id.bsr\"" "$dir/index.json" 2>/dev/null && listed=1
    BSR_KEY_PASSPHRASE=$KEY_PASS "$BSR" pack "data/$id.json" --out "$TMP/$id.bsr" --key "$PUBKEY" >/dev/null 2>"$TMP/err" \
      || { bad "$id: $(tail -1 "$TMP/err")"; continue; }
    bsr_good "$TMP/$id.bsr" || { bad "$id: signed file doesn't verify (left unchanged)"; continue; }
    if (( listed )); then mv -f "$TMP/$id.bsr" "$out"
    else BSR_KEY_PASSPHRASE=$KEY_PASS "$BSR" pack "data/$id.json" --out "$out" --key "$PUBKEY" --library >/dev/null 2>"$TMP/err" \
           && bsr_good "$out" || { bad "$id: couldn't list it in $dir/index.json"; continue; }
    fi
    ok "$id"
  done
}

step_check() {
  head_ "Checking what's signed (no passphrase needed)"
  local u out f d
  if [[ -x $APKSIGNER ]]; then
    for u in $(unsigned_apks); do out=${u%-unsigned.apk}.apk
      if apk_good "$out"; then [[ $out -nt $u ]] && ok "$(basename "$out")" || bad "$(basename "$out") is older than its unsigned build: sign again"
      else bad "$(basename "$out"): not signed with the release certificate"; fi
    done
  fi
  for d in app/library library-reserved; do
    [[ -d $d ]] || continue; local n=0 m=0
    for f in "$d"/*.bsr; do n=$((n+1)); bsr_good "$f" && m=$((m+1)) || bad "$f: not signed by $PUBLISHER_FP"; done
    (( m == n )) && ok "$d: all $n Bibles signed by $PUBLISHER_FP"
  done
  for d in "${SITES[@]}"; do [[ -f $d/files/SHA256SUMS ]] || continue
    sums_good "$d/files/SHA256SUMS" && ok "$d: download list signed" || bad "$d: download list not signed (or changed since)"
  done
}

# ---- Run ----
echo "Bible Speed Reader $VERSION$( ((DRY)) && echo ' — dry run, nothing will be signed')"
case $STEP in
  release) (( DRY )) || { ask_keystore; ask_publisher; }; step_apks; step_site && step_sums ;;
  apks)    (( DRY )) || ask_keystore;  step_apks ;;
  site)    step_site ;;
  sums)    (( DRY )) || ask_publisher; step_sums ;;
  bibles)  (( DRY )) || ask_publisher; step_bibles "$@" ;;
  check)   step_check ;;
  *) die "Unknown step: $STEP (release, apks, site, sums, bibles, check)" ;;
esac
KS_PASS=; KEY_PASS=

head_ "Summary"
echo "  ${#done_list[@]} done, ${#problems[@]} problem(s)."
for p in "${problems[@]}"; do printf '  \e[31m✗\e[0m %s\n' "$p"; done
(( ${#problems[@]} == 0 ))
