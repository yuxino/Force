#!/usr/bin/env bash
set -euo pipefail

# Signature policy: reject ad-hoc signatures by default. GitHub Actions release
# runners keep the documented ad-hoc policy (see docs/releases); set
# FORCE_ALLOW_AD_HOC=1 to opt in explicitly elsewhere. FORCE_TEAM_ID pins the
# expected signing team; otherwise it is taken from the signing certificate.

die() {
  printf 'package-macos: %s\n' "$1" >&2
  exit 1
}

# Sets signing_authority to the leaf signing identity ('' for allowed ad-hoc).
verify_bundle_signature() {
  local bundle="$1" expected_identifier="$2"
  local details allow_ad_hoc identifier team expected_team certificate subject
  if ! details="$(codesign -dv --verbose=4 "$bundle" 2>&1)"; then
    die "cannot read the code signature of $bundle: $details"
  fi
  if grep -q '^Signature=adhoc' <<<"$details"; then
    allow_ad_hoc="${FORCE_ALLOW_AD_HOC:-}"
    if [[ -z "$allow_ad_hoc" && "${GITHUB_ACTIONS:-}" == true ]]; then
      allow_ad_hoc=1
    fi
    if [[ "$allow_ad_hoc" != 1 ]]; then
      die 'ad-hoc signature rejected; sign with an Apple Development or Developer ID identity (explicit opt-in: FORCE_ALLOW_AD_HOC=1).'
    fi
    echo 'package-macos: ad-hoc signature accepted by explicit policy; this artifact is not notarized.' >&2
    signing_authority=''
    return 0
  fi
  if ! grep -Eq '^Authority=(Apple Development:|Developer ID Application:)' <<<"$details"; then
    die "signature authority is not Apple Development or Developer ID Application:
$details"
  fi
  signing_authority="$(awk '/^Authority=/ { sub(/^Authority=/, ""); print; exit }' <<<"$details")"
  identifier="$(awk -F= '/^Identifier=/ { print $2; exit }' <<<"$details")"
  if [[ "$identifier" != "$expected_identifier" ]]; then
    die "signed bundle identifier '$identifier' does not match expected '$expected_identifier'."
  fi
  team="$(awk -F= '/^TeamIdentifier=/ { print $2; exit }' <<<"$details")"
  if [[ ! "$team" =~ ^[A-Z0-9]{10}$ ]]; then
    die "missing or malformed signing TeamIdentifier: '${team:-<none>}'."
  fi
  expected_team="${FORCE_TEAM_ID:-}"
  if [[ -z "$expected_team" ]]; then
    if ! certificate="$(security find-certificate -c "$signing_authority" -p 2>/dev/null)"; then
      die "signing certificate '$signing_authority' was not found in the keychain."
    fi
    if ! subject="$(openssl x509 -noout -subject <<<"$certificate")"; then
      die "cannot parse the signing certificate for '$signing_authority'."
    fi
    expected_team="$(sed -n 's/.*OU *= *\([A-Z0-9]\{1,\}\).*/\1/p' <<<"$subject")"
    if [[ -z "$expected_team" ]]; then
      die "cannot determine the expected team from the certificate subject: $subject"
    fi
  fi
  if [[ "$team" != "$expected_team" ]]; then
    die "signing TeamIdentifier '$team' does not match expected team '$expected_team'."
  fi
  if ! grep -q '^Timestamp=' <<<"$details"; then
    die 'signature has no secure timestamp; rebuild with scripts/build-macos.sh --release --production.'
  fi
}

sign_disk_image() {
  local dmg="$1"
  if [[ -z "$signing_authority" ]]; then
    echo 'package-macos: leaving the DMG unsigned (ad-hoc app signature).' >&2
    return 0
  fi
  if ! codesign --force --timestamp --sign "$signing_authority" "$dmg"; then
    die "failed to sign $dmg with '$signing_authority' (the secure timestamp requires network access)."
  fi
  codesign --verify --strict "$dmg" || die "DMG signature verification failed for $dmg."
}

main() {
  local workspace version architecture native_architecture bundle output dmg
  local plist_version plist_identifier
  workspace="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  cd "$workspace"
  version="$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)"
  [[ -n "$version" ]] || die 'cannot read the version from Cargo.toml.'
  architecture="${CARGO_BUILD_TARGET:-$(rustc -vV | awk '/^host:/ {print $2}')}"
  architecture="${architecture%%-*}"
  case "$architecture" in
    aarch64|x86_64) ;;
    *) die "unsupported macOS architecture: $architecture" ;;
  esac
  bundle="$workspace/build/Force.app"
  if [[ ! -x "$bundle/Contents/MacOS/force" ]]; then
    die 'build/Force.app is missing its executable; run scripts/build-macos.sh --release --production first.'
  fi
  native_architecture="$(uname -m)"
  if [[ "${architecture/aarch64/arm64}" == "$native_architecture" ]]; then
    if [[ "$("$bundle/Contents/MacOS/force" --version)" != "Force $version" ]]; then
      die "the bundled executable does not report version 'Force $version'."
    fi
  fi
  plist_version="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$bundle/Contents/Info.plist")" \
    || die 'cannot read CFBundleShortVersionString from the bundle Info.plist.'
  [[ "$plist_version" == "$version" ]] || die "bundle version '$plist_version' does not match Cargo.toml version '$version'."
  plist_identifier="$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$bundle/Contents/Info.plist")" \
    || die 'cannot read CFBundleIdentifier from the bundle Info.plist.'
  [[ "$plist_identifier" == app.yuxino.force ]] || die "bundle identifier '$plist_identifier' is not the production identifier app.yuxino.force."
  lipo "$bundle/Contents/MacOS/force" -verify_arch "${architecture/aarch64/arm64}" \
    || die "the executable does not contain the $architecture slice."
  codesign --verify --deep --strict "$bundle" || die "signature verification failed for $bundle."
  verify_bundle_signature "$bundle" app.yuxino.force
  output="$workspace/build/release"
  mkdir -p "$output"
  # Global so the EXIT trap still sees it after main returns.
  staging="$(mktemp -d "$workspace/build/.force-dmg.XXXXXX")"
  trap 'rm -rf "$staging"' EXIT
  ditto "$bundle" "$staging/Force.app"
  ln -s /Applications "$staging/Applications"
  dmg="$output/Force-v$version-macos-$architecture.dmg"
  hdiutil create -quiet -volname Force -srcfolder "$staging" -ov -format UDZO "$dmg" \
    || die "hdiutil failed to create $dmg."
  hdiutil verify -quiet "$dmg" || die "the created DMG failed its checksum verification: $dmg."
  sign_disk_image "$dmg"
  echo "Created Force-v$version-macos-$architecture.dmg"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
