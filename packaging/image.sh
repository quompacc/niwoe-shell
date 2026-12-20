# packaging/image.sh: sourced by build.sh, sign.sh and verify.sh.
# Sets $image to the Void image pinned in packaging/images.lock, or to
# NIWOE_BUILD_IMAGE, which must be pinned by digest as well.
# Needs $root (the repository) and die().
image=${NIWOE_BUILD_IMAGE:-$(sed -n 's/^void=//p' "$root/packaging/images.lock")}
if ! printf '%s\n' "$image" | grep -Eq '^[a-z0-9./_-]+@sha256:[0-9a-f]{64}$'; then
    die "image '$image' is not pinned by digest (packaging/images.lock)"
fi
