# Signing keys: setup and handling

Bible Speed Reader uses **three separate keys**. Keep them apart. A leak of one shouldn't
compromise the others.

| Key | Protects | Tool | If lost | If stolen |
|---|---|---|---|---|
| **Publisher key** (Ed25519) | The Bible texts (`.bsr` packages): readers see "✓ Verified" | `bsr key …` | Restore from the paper key. Without it, ship a new key in an app update. | Attacker can sign altered texts that show as Verified. Rotate immediately (below). |
| **Android app key** (keystore) | APK updates: Android only installs updates signed by the same key | `keytool` / `apksigner` | **You can never update the app again.** Users must uninstall and reinstall. | Attacker can ship "updates" that replace the app. |
| **Release signing** (SSH or OpenPGP) | Git tags and release tarballs that the AUR/GitHub builds trust | `git tag -s`, `ssh-keygen -Y sign` | Make a new one and announce it. | Attacker can forge release tags. |

> Nothing in this repository should ever contain a private key. `.gitignore` excludes all of `keys/`,
> and the development key in `keys/publisher.private.jwk` is **for development only**.

---

## 1. Publisher key ceremony (do this once, offline)

> **Shortcut:** `bash tools/key-ceremony.sh` (from `build-files/`) walks through §1 and §2 in
> one go: publisher key, paper key (typed back to check your handwriting with
> `bsr key check-paper`), Android keystore, trust list, re-signing and verification. It writes
> the public fingerprints to `keys/FINGERPRINTS.txt`. Run it yourself in a plain terminal and
> re-run it if interrupted: finished steps are skipped.

### What you need
- A computer you can take **offline** for the ceremony. Ideally boot a live USB (e.g. Tails)
  with networking disabled, so the key never touches a machine that's been online.
- The `bsr` binary built from a **tagged** source release (`cargo build --release -p bsr`) on
  your normal machine, plus its SHA-256 checksum. Copy both to a USB stick.
- Two USB drives for encrypted backups, plus paper and pen.
- A passphrase of **six random words** (diceware), e.g. roll dice with the EFF word list.
  Write it down and store it separately from the paper key.

### Steps
```sh
# On the offline machine, from the USB stick:
sha256sum bsr                         # compare with the checksum you noted online
./bsr key new --out publisher.bsrkey --name "Bible Speed Reader"
#   → asks for the passphrase twice (hidden), encrypts with Argon2id (256 MiB) + AES-256-GCM
#   → prints the public key and FINGERPRINT, e.g. 3fa1-09c2-77de-b410

./bsr key backup publisher.bsrkey     # asks for the passphrase, prints the PAPER KEY
```

1. **Paper key:** copy the 55 characters by hand, twice, onto two sheets. Label each with the
   fingerprint and date. Store them in two different safe places (e.g. a home safe and a trusted
   person). It's typo-tolerant (O/0, I/1/L) and checksummed. Check a copy with `bsr key check-paper publisher.bsrkey`; restore with `bsr key restore`.
2. **Encrypted key file:** copy `publisher.bsrkey` to both USB drives. Without the passphrase
   it's useless to a thief, but don't publish it.
3. **Fingerprint:** write it down. It's public. Publish it in the README, on the website and in
   release notes, so readers and translators can check "Verified" means *your* key.
4. Shut the machine down. A live USB leaves nothing behind.

### Trust the new key and retire the development key
On your normal machine (the key file is only needed for its *public* half here):
```sh
bsr key info publisher.bsrkey                          # no passphrase needed
bsr trust add --key publisher.bsrkey --name "Bible Speed Reader"
bsr trust list
bsr trust remove 1edc-328d-7d40-84f2                   # the development key
```

### Sign the library
Signing needs the private key, so do it on the offline machine (or an air-gapped one):
```sh
# copy app/library/*.bsr to the offline machine, then:
bsr resign library/ --key publisher.bsrkey             # verifies each package, then re-signs it
# copy library/ back, and check on the online machine:
for f in app/library/*.bsr; do bsr verify "$f"; done   # each must say "signed by Bible Speed Reader"
```
`resign` refuses packages whose current signature is invalid, so it can't launder an altered
text. New texts go `bsr import-vpl … → bsr pack --key publisher.bsrkey`.

### Rotation (or if the key is stolen)
See [section 4, Changing keys](#4-changing-keys-later).

---

## 2. Android app signing key

Android ties every future update to the key that signed the first published APK. **Back it up
like the publisher key.**

```sh
# Offline machine, once. Uses the JDK's keytool. Pick a strong store password.
keytool -genkeypair -v -keystore bible-speed-reader-release.jks -alias bsr \
        -keyalg EC -groupname secp256r1 -validity 10000 \
        -dname "CN=Bible Speed Reader"
keytool -list -v -keystore bible-speed-reader-release.jks   # note the SHA-256 certificate fingerprint
```
Sign each release APK with `apksigner` (Android build-tools), then verify it:
```sh
apksigner sign --ks bible-speed-reader-release.jks --ks-key-alias bsr --out app-release.apk app-release-unsigned.apk
apksigner verify --print-certs app-release.apk
```
Publish the certificate's SHA-256 fingerprint next to the publisher fingerprint, so people who
sideload the APK can check it (e.g. with *AppVerifier*).

Development builds in this repo use a throw-away keystore (`keys/android-dev.jks`). APKs signed
with it **must not** be given to anyone: a real release signed with a different key couldn't update them.

---

## 3. Release signing (Git tags and tarballs)

The AUR package builds from a GitHub tag, so the tag itself should be signed:
```sh
git config --global gpg.format ssh
git config --global user.signingkey ~/.ssh/id_ed25519_release.pub
git tag -s v0.3.0 -m "Bible Speed Reader 0.3.0"
git tag -v v0.3.0
```
In the PKGBUILD, the `sha256sums` pin the exact tarball. `updpkgsums` fills them in after you push the tag.

### The download list (onion site)

`tools/build-site.py` writes `dist/site/files/SHA256SUMS` and the publisher's public key as
`files/publisher.pem`. Sign the list in your own terminal (it asks for the key's passphrase):
```sh
rust/target/release/bsr sign-sums dist/site/files/SHA256SUMS --key keys/publisher.bsrkey
rust/target/release/bsr verify-sums dist/site/files/SHA256SUMS
```
Anyone can check it with plain OpenSSL (the download page shows how). The tool signs only text in
`sha256sum` format, so the publisher key can't be tricked into signing anything else. Rebuilding
the site keeps the signature as long as the list is unchanged.

## Signing a release in one go: `tools/sign-release.sh`

Asks each passphrase once, tests it before signing anything, signs, then verifies every file
against the pinned fingerprints (APK certificate `d6af48a0…44ee`, publisher key `ce59-9c5a-52fd-422c`).
A file that doesn't verify is never put in place of a good one.
```sh
tools/sign-release.sh check                         # what's signed and what isn't (no passphrase)
tools/sign-release.sh --dry-run release             # what would be signed
tools/sign-release.sh release                       # APKs → rebuild sites → download list
tools/sign-release.sh bibles library-reserved ID... # Bibles from data/ID.json (or app/library)
```
`--force` signs again even when a valid signed file is already there. Voice packs need no signing.

## Keeping the keys safe

Everything rests on three secrets. Whoever holds one can impersonate the project:

| Secret | Where | What a thief could do |
|---|---|---|
| Publisher key (`publisher.bsrkey`, ce59-…) | encrypted file + 2 paper keys | sign fake Bibles and download lists that show ✓ Verified |
| Android release keystore (`bible-speed-reader-release.jks`) | password-protected file | ship a fake update that installs over the real app |
| Onion service key (`hs_ed25519_secret_key` on the server) | `/var/lib/tor/<service>/` | run a fake site at our exact onion address |

- Keep the publisher key and the release keystore **off the everyday PC** when not signing: on an
  encrypted USB stick, plugged in only to sign. Their passphrases never go in files or chat.
- Back up the onion key offline (encrypted). If the server dies, the backup keeps the same address;
  if the key is stolen, move to a new address and say so on the old one while you still can.
- `keys/publisher.private.jwk` is the old **development** key (1edc-…), no longer trusted by the
  app. It can't sign anything that verifies, but don't use it for anything real.

---

## 4. Changing keys later

Which case you're in matters more than which key: **before the first public release** every key
can be replaced freely, because no installed app depends on it yet. After release, changes have
to be carried by an app update.

### Just the passphrase (same key)
* Publisher key: rebuild the file from the paper key with a new passphrase, check it, then swap it in.
  ```sh
  bsr key restore --out keys/publisher-new.bsrkey --name "Bible Speed Reader"   # asks for the paper key + NEW passphrase
  bsr key info keys/publisher-new.bsrkey      # fingerprint must be unchanged
  mv keys/publisher-new.bsrkey keys/publisher.bsrkey
  ```
  Update both USB copies; the paper key stays the same.
* Android keystore: `keytool -storepasswd -keystore keys/bible-speed-reader-release.jks`
  (PKCS12 uses one password for the store and the key).

### Replace a key before the first release (nothing published yet)
Retire the current keys and run the ceremony again; it only creates files that don't exist.
```sh
D=keys/retired-$(date +%F); mkdir -p "$D"
mv keys/publisher.bsrkey keys/bible-speed-reader-release.jks keys/FINGERPRINTS.txt keys/.paper-key-confirmed-* "$D"/
bash tools/key-ceremony.sh                  # new publisher key, paper key, keystore; re-signs the library
bsr trust remove OLD-FINGERPRINT            # e.g. ce59-9c5a-52fd-422c; the ceremony only removes the dev key
bsr trust list                              # only the new key should be listed
```
To replace only one of the two keys, move only that file. Destroy the retired paper keys once the
new ones are stored. Rebuild the installers afterwards (the trusted key list ships inside the app).

### Publisher key after release
The app trusts the list in `app/js/trusted-keys.js`, which ships *inside* each app version.
1. Generate a new key (move the old file aside, run the ceremony). Keep the old key trusted:
   don't `trust remove` it yet.
2. The ceremony re-signs the library with the new key. Release an app update.
3. If the old key was **stolen**, remove it in that same update (`bsr trust remove …`) and say so
   publicly with both fingerprints. Older app versions still trust the stolen key, so urge
   everyone to update. If it was only routine rotation, remove it a release or two later.
4. Lost (not stolen) and no paper key? Same as routine rotation: packages signed with the old key
   keep verifying until it's removed.

### Android signing key after release
Android only installs an update signed by the same key, or by a key the old one has vouched for
(APK Signature Scheme v3 rotation, Android 9+). **Keep the old keystore forever**: it's needed to sign the proof.
```sh
BT=~/Android/Sdk/build-tools/36.1.0
$BT/apksigner rotate --out keys/apk-lineage.bin \
    --old-signer --ks keys/retired-…/bible-speed-reader-release.jks --ks-key-alias bsr \
    --new-signer --ks keys/bible-speed-reader-release.jks --ks-key-alias bsr
$BT/apksigner sign --ks keys/retired-…/bible-speed-reader-release.jks --ks-key-alias bsr \
    --next-signer --ks keys/bible-speed-reader-release.jks --ks-key-alias bsr \
    --lineage keys/apk-lineage.bin --rotation-min-sdk-version 28 \
    --out app-release.apk app-universal-release-unsigned.apk
$BT/apksigner verify -v --print-certs app-release.apk
```
Devices on Android 9+ switch to the new key; older devices keep checking the old one. If the
Android key is **lost** after release, existing installs can't be updated: users must uninstall
and install the new app (their reading position is lost). That's why it needs two backups.
Publish the new certificate fingerprint alongside the old one.

---

## Checklist before any public release
- [ ] Publisher key generated offline; paper key ×2 and encrypted file ×2 stored separately
- [ ] Fingerprint published; development key removed from `trusted-keys.js`
- [ ] All `app/library/*.bsr` re-signed and checked with `bsr verify`
- [ ] Android release keystore created, backed up, and its certificate fingerprint published
- [ ] Release tag signed; PKGBUILD checksums updated
- [ ] Contact details filled in `app/js/site-config.js`
- [ ] Download list signed (`bsr sign-sums`) and checked with `bsr verify-sums` and OpenSSL
- [ ] Publisher key and release keystore moved back to offline storage
