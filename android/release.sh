#!/usr/bin/env bash
# Publish the version in Cargo.toml, which installed copies then offer to install.
#
#   RELEASE_KEYSTORE=path/to/key.p12 android/release.sh NOTES.md
set -euo pipefail
fail() {
    echo "release.sh: $1" >&2
    exit 1
}
notes=${1:?Usage: release.sh NOTES.md}
[[ -f $notes ]] || fail "no such file: $notes"
[[ -f ${RELEASE_KEYSTORE:-} ]] || fail "set RELEASE_KEYSTORE to the release key"
[[ $(git branch --show-current) == main && -z $(git status --porcelain) ]] || fail "commit everything on main first"
git fetch --quiet --tags origin
[[ $(git rev-parse HEAD) == "$(git rev-parse origin/main)" ]] || fail "main differs from origin/main"
source android/env.sh
metadata=$(cargo metadata --locked --format-version 1)
package() { jq -er --arg name "$1" ".packages[] | select(.name==\$name) | $2" <<< "$metadata"; }
version=$(package gpui-android-game-physics-lab .version)
updater=$(dirname "$(package gpui-mobile-updater .manifest_path)")
tag=v$version
if git rev-parse --quiet --verify "refs/tags/$tag" > /dev/null; then
    fail "$tag exists; raise the version in Cargo.toml"
fi

bash android/package.sh
apk=dist/gpui-android-game-physics-lab-arm64-v8a.apk
# An app signed by anyone else cannot replace the installed one.
signer=$("$(latest "$ANDROID_HOME/build-tools")/apksigner" verify --print-certs "$apk" |
    sed -n 's/.*certificate SHA-256 digest: //p')
expected=$(openssl x509 -in android/release-cert.pem -outform der | openssl dgst -sha256 -r | cut -d' ' -f1)
[[ $signer == "$expected" ]] || fail "the APK is not signed with the release key"

# Installed copies of the last few versions download a patch instead of the APK.
mkdir -p .tmp
work=$(mktemp -d "$PWD/.tmp/release.XXXXXX")
trap 'rm -rf "$work"' EXIT
previous=()
while read -r old; do
    gh release download "$old" --pattern "$(basename "$apk")" --output "$work/$old.apk"
    previous+=(--previous "$work/$old.apk")
done < <(gh release list --limit 3 --exclude-drafts --exclude-pre-releases --json tagName --jq '.[].tagName')
export KEYSTORE_PASS=${RELEASE_KEYSTORE_PASS:-android}
bash "$updater/scripts/stored.sh" "$apk" "$work/copy.apk" --ks "$RELEASE_KEYSTORE" --ks-pass env:KEYSTORE_PASS
bash "$updater/scripts/manifest.sh" --notes "$notes" --output dist/update.json \
    --base-url "https://github.com/alexgorbatchev/gpui-android-game-physics-lab/releases/download/$tag" \
    "${previous[@]}" --stored "$work/copy.apk" "$apk" > "$work/patches"
patches=()
while IFS= read -r patch; do patches+=("$patch"); done < "$work/patches"

git tag "$tag"
git push --quiet origin "$tag"
gh release create "$tag" --verify-tag --title "Physics Lab $version" --notes-file "$notes" "$apk" dist/update.json "${patches[@]}"
