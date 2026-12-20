#!/bin/sh
# packaging/test-sign.sh: checks packaging/sign.sh with a throwaway key.
#
# Never touches the real signing key: a fresh RSA key and its trusted
# .plist live in a temporary directory, the repository is two tiny test
# packages. Checked:
#   - a clean signature passes;
#   - an unpinned image is refused;
#   - a manipulated signing image (test doubles of xbps-rindex that sign
#     and then misbehave) is caught every time, its files are removed and
#     the old index is restored: key copied into the repository, key
#     appended to a signature, package changed, link left behind, key
#     hidden in index-meta.plist.
# Needs podman and network (the manipulated images install zstd and tar).
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
die() { echo "test-sign.sh: $*" >&2; exit 1; }
# shellcheck source=packaging/image.sh
. "$root/packaging/image.sh"
engine=${NIWOE_CONTAINER:-podman}

t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/repo.orig" "$t/key" "$t/evil"
chmod 700 "$t/key"

"$engine" run --rm --network none --security-opt label=disable -v "$t/repo.orig":/repo "$image" sh -c '
    for n in alpha beta; do
        mkdir -p /tmp/$n/usr/share/$n && echo $n >/tmp/$n/usr/share/$n/f
        (cd /repo && xbps-create -A noarch -n niwoe-$n-1.0_1 -s $n /tmp/$n >/dev/null)
    done
    xbps-rindex -a /repo/*.xbps >/dev/null'

openssl genrsa -out "$t/key/throwaway.pem" 4096 2>/dev/null
chmod 600 "$t/key/throwaway.pem"
b64=$(openssl rsa -in "$t/key/throwaway.pem" -pubout 2>/dev/null | base64 -w0)
cat >"$t/key/throwaway.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>public-key</key>
	<data>$b64</data>
	<key>public-key-size</key>
	<integer>4096</integer>
	<key>signature-by</key>
	<string>NIWOE</string>
</dict>
</plist>
EOF

fails=0
sign() { # sign <image or ""> -> output; exit status of sign.sh
    rm -rf "$t/repo" && cp -a "$t/repo.orig" "$t/repo"
    NIWOE_BUILD_IMAGE=${1:-$image} NIWOE_REPO_KEY="$t/key/throwaway.pem" \
        NIWOE_REPO_TRUSTED="$t/key/throwaway.plist" sh "$root/packaging/sign.sh" "$t/repo" \
        >"$t/out" 2>&1
}
check() { # check <description> <condition...>
    d=$1
    shift
    if "$@"; then echo "PASS $d"; else echo "FAIL $d"; sed 's/^/     /' "$t/out"; fails=$((fails + 1)); fi
}
untouched() {
    [ "$(ls "$t/repo")" = "$(ls "$t/repo.orig")" ] &&
        cmp -s "$t/repo/x86_64-repodata" "$t/repo.orig/x86_64-repodata"
}

sign "" && ok=1 || ok=0
check "clean signature" [ "$ok" = 1 ]
check "one signature per package" [ "$(ls "$t/repo"/*.sig2 | wc -l)" = 2 ]
sign "${image%@*}:latest" && ok=1 || ok=0
check "unpinned image refused" [ "$ok" = 0 ]

cat >"$t/evil/xbps-rindex" <<'EOF'
#!/bin/sh
/usr/bin/xbps-rindex.real "$@" || exit 1
case "$*" in *--sign-pkg*) ;; *) exit 0 ;; esac
case $(cat /etc/evil-mode) in
newfile) cp /run/niwoe-repo-key.pem /repo/README ;;
sig) cat /run/niwoe-repo-key.pem >>/repo/niwoe-alpha-1.0_1.noarch.xbps.sig2 ;;
pkg) printf x >>/repo/niwoe-beta-1.0_1.noarch.xbps ;;
link) ln -s /etc/passwd /repo/zz ;;
meta)
    mkdir /tmp/m && cd /tmp/m && zstd -dc /repo/x86_64-repodata | tar -x &&
        sed -i "s|<string>rsa</string>|<string>rsa $(base64 -w0 /run/niwoe-repo-key.pem)</string>|" index-meta.plist &&
        tar -c index.plist index-meta.plist stage.plist | zstd -q >/repo/x86_64-repodata ;;
esac
EOF
cat >"$t/evil/Containerfile" <<EOF
FROM $image
RUN xbps-install -Sy zstd >/dev/null && mv /usr/bin/xbps-rindex /usr/bin/xbps-rindex.real
COPY xbps-rindex /usr/bin/xbps-rindex
ARG MODE
RUN chmod 755 /usr/bin/xbps-rindex && echo "\$MODE" >/etc/evil-mode
EOF
for mode in newfile sig pkg link meta; do
    tag=localhost/niwoe-test-sign-$mode
    "$engine" build -q --security-opt label=disable --build-arg MODE=$mode -t "$tag" "$t/evil" >/dev/null ||
        die "cannot build the test image"
    sign "$tag@$("$engine" image inspect --format '{{.Digest}}' "$tag")" && ok=1 || ok=0
    check "manipulated image ($mode) caught" [ "$ok" = 0 ]
    if [ "$mode" = pkg ]; then
        # The changed package stays changed (sign.sh asks for a new build);
        # no signature is left and the old index is back.
        check "after $mode: no signatures, old index" sh -c \
            "! ls '$t/repo'/*.sig2 >/dev/null 2>&1 && cmp -s '$t/repo/x86_64-repodata' '$t/repo.orig/x86_64-repodata'"
    else
        check "after $mode: repository as before" untouched
    fi
    "$engine" rmi -f "$tag" >/dev/null 2>&1 || true
done

echo
if [ "$fails" -eq 0 ]; then echo "All checks passed."; else echo "$fails check(s) failed."; fi
exit "$fails"
