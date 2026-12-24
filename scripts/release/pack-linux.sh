#!/bin/sh
# The packages of the two families of Linux, made out of the archive of the
# release: the `.deb` of the Debian family (Debian, Ubuntu, Linux Mint) and
# the `.rpm` of the RPM family (Fedora, RHEL and its rebuilds, openSUSE).
#
#   scripts/release/pack-linux.sh <asset> <arch of the deb> <arch of the rpm>
#
# Run it from the root of the tree, after the workflow made the directory
# `dist/ahk-v<version>-<asset>/` and its archive, with `VERSION` in the
# environment:
#
#   VERSION=0.8.1 scripts/release/pack-linux.sh x86_64-linux-gnu amd64 x86_64
#   VERSION=0.8.1 scripts/release/pack-linux.sh aarch64-linux-gnu arm64 aarch64
#
# WHY out of the archive and not out of the tree: the archive is the file the
# page of the release carries and the digests of the release name. A package
# that holds anything else is a second release with no page of its own. The
# rpm is literally built from the `.tar.gz` that is published (`Source0`).
#
# WHY `dpkg-deb` and `rpmbuild`, and not one program for the two: they are
# the programs their families install with, the policies of the families are
# written against them, and the runner has the first and gets the second with
# one `apt install`. A third program would be a third thing that moves under
# a release.
#
# WHERE THE BINARY LIVES IN A PACKAGE: under `/usr/lib/ahk` (the deb) or
# `/usr/libexec/ahk` (the rpm), and `/usr/bin/ahk` is a link to it. The
# runner looks for the helpers of the window and of the tray under `helper/`
# beside the file it was started from (`the_helper_of_the_window`, in
# `crates/ahk-box/src/desktop.rs`), and `/proc/self/exe` names the real file
# and not the link: so the helpers sit beside the binary, and `/usr/bin`
# holds a name and not a folder of Python programs. Without them the `Gui`
# of a script refuses, and it refuses with the reason of a desktop that makes
# no window -- which is not what is missing.
#
# THE FLOOR: the binary is built against the glibc 2.31 of the bullseye image
# and asks for no symbol above `GLIBC_2.30` (measured with `readelf
# --dyn-syms`), and the two packages say that floor in their dependencies. A
# package that promised less would install on a machine that cannot run it,
# and one that promised more would refuse a machine that can.
#
# WHAT THE BACKEND OPENS AT RUN TIME: the binary links `libc`, `libm`,
# `libpthread`, `libdl` and `libgcc_s` and nothing else (`readelf -d`), and
# opens the rest when a script asks for it: `libX11.so.6`, `libXtst.so.6`,
# `libXext.so.6`, `libXrandr.so.2`, `libXi.so.6`, `libXfixes.so.3` and
# `libxkbcommon.so.0`, and the helpers, which are Python with GTK. They are
# recommended and not required: a machine that runs scripts with no window,
# no pointer and no keyboard keeps the right to be small.

set -eu

asset="${1:-}"
deb_arch="${2:-}"
rpm_arch="${3:-}"

if [ -z "$asset" ] || [ -z "$deb_arch" ] || [ -z "$rpm_arch" ]; then
    echo "usage: $0 <asset> <arch of the deb> <arch of the rpm>" >&2
    exit 2
fi

if [ -z "${VERSION:-}" ]; then
    echo "the VERSION of the release is not in the environment" >&2
    exit 2
fi

for tool in dpkg-deb rpmbuild ar readelf install sed gzip md5sum; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo ">> $tool is not on this machine" >&2
        echo ">> on a runner of Ubuntu: sudo apt-get install -y --no-install-recommends rpm" >&2
        exit 2
    fi
done

name="ahk-v${VERSION}-${asset}"
dir="dist/$name"
archive="dist/$name.tar.gz"

# A gate that fails says what it saw, so the log of the program that did not
# do its work is printed before the name of the check.
fail() {
    echo ">> $1" >&2
    exit 1
}

maintainer="Dan Alec <danalec@gmail.com>"
url="https://github.com/danalec/ahk"
synopsis="An AutoHotkey interpreter written in Rust"

deb_depends="libc6 (>= 2.31), libgcc-s1"
deb_recommends="gir1.2-gtk-3.0, libx11-6, libxext6, libxfixes3, libxi6, libxrandr2, libxkbcommon0, libxtst6, python3, python3-gi"
rpm_requires="glibc >= 2.31"
# The rpm family does not spell the name of a package the same way from one
# member to the next: the PyGObject is `python3-gobject` on Fedora and on
# RHEL, and `python3-gi` on openSUSE. So the libraries are recommended by
# the name of the file the backend opens -- the soname -- and not by the name
# of the package, which every member of the family provides; and the two
# names of the PyGObject are both written, because a recommendation that
# names a package the machine does not have is skipped and not refused, which
# is what a weak dependency is for.
#
# WHY packages and not paths for the Python and for the typelib of the Gtk:
# the zypper of openSUSE did not follow a recommendation written as the path
# of a file when this was measured (Leap 16 and Tumbleweed installed the
# packages and the sonames, and not the typelib named by its path). `python3`
# is the same name on every member of the family. The typelib of the Gtk is a
# package of its own on openSUSE only: Fedora and RHEL carry it inside their
# gtk3, which the soname of the library brings.
rpm_recommends="python3, python3-gobject, python3-gi, libgtk-3.so.0()(64bit), typelib-1_0-Gtk-3_0, libX11.so.6()(64bit), libXext.so.6()(64bit), libXfixes.so.3()(64bit), libXi.so.6()(64bit), libXrandr.so.2()(64bit), libXtst.so.6()(64bit), libxkbcommon.so.0()(64bit)"

# The gate of the content. A package is made of what the archive carries, and
# a file that is not there is a package that lacks it: the helpers are the
# ones a script of a window needs, and a package without them installs and
# then refuses the window.
for file in ahk LICENSE README.md helper/ahk-gui.py helper/ahk-tray.py \
    share/applications/ahk.desktop; do
    if [ ! -f "$dir/$file" ]; then
        echo ">> $dir/$file is not in the archive of the release" >&2
        exit 1
    fi
done
if [ ! -d "$dir/share/icons/hicolor" ]; then
    echo ">> $dir/share/icons/hicolor is not in the archive of the release" >&2
    exit 1
fi
if [ ! -f "$archive" ]; then
    echo ">> $archive is not made: the rpm is built out of it" >&2
    exit 1
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
trap 'rm -rf "$scratch"; exit 130' INT TERM

# The floor of glibc, measured on the binary the packages are about to carry:
# the dependency is written from what the binary asks for and not from what
# the last release asked for. The versions are compared as versions, and a
# `GLIBC_2.4` is not a `GLIBC_2.40`. `readelf` is asked of the machine with
# the other tools: a gate that is skipped when its tool is missing is a gate
# that is missing.
highest="$(readelf --dyn-syms "$dir/ahk" | grep -o 'GLIBC_[0-9][0-9.]*' | sort -uV | tail -n 1)"
echo ">> the binary asks for $highest at most"
if [ "$(printf '%s\n' "$highest" GLIBC_2.31 | sort -V | tail -n 1)" != "GLIBC_2.31" ]; then
    echo ">> the binary asks for $highest, and the packages promise glibc 2.31" >&2
    exit 1
fi

# ---- the description of the two packages
# The text is the same, and the place of the helpers is not: each package
# names the place of its own family.
about() {
    libdir_of_the_package="$1"
    floor_of_the_family="$2"
    cat <<EOF
$synopsis: a lexer, a parser, a runtime and the built-in names of the dialect
of v2, with the dialect of v1 behind a flag (--dialect=v1). The runner reads a
script from the standard input or from a file, and writes the report of the
run as JSON on the standard output.

On Linux the backend drives the machine: the keyboard and the pointer through
uinput, the hotkeys and the hotstrings, the windows and the screen, the
clipboard, the files and the processes. The windows of a script (the Gui
class) and the tray are drawn by a helper of Python and GTK that travels with
the package, under $libdir_of_the_package/helper.

The binary is the one of the release, built against glibc 2.31, and $floor_of_the_family
EOF
}

deb_floor="the package installs on Debian 12 and later, on Ubuntu 22.04 and
later, and on the editions of Linux Mint that are made of them."

rpm_floor="the package installs on Fedora, on RHEL 9 and its rebuilds, and on
openSUSE Leap."

# ---- the deb
root="$scratch/deb/ahk"
deb_libdir="/usr/lib/ahk"
deb_doc="/usr/share/doc/ahk"

install -d "$root$deb_libdir/helper" "$root/usr/bin" "$root/usr/share/icons" "$root$deb_doc"
install -m755 "$dir/ahk" "$root$deb_libdir/ahk"
for helper in ahk-gui.py ahk-tray.py; do
    install -m644 "$dir/helper/$helper" "$root$deb_libdir/helper/$helper"
done
ln -s "$deb_libdir/ahk" "$root/usr/bin/ahk"
install -Dm644 "$dir/share/applications/ahk.desktop" \
    "$root/usr/share/applications/ahk.desktop"
cp -r "$dir/share/icons/hicolor" "$root/usr/share/icons/hicolor"
install -m644 "$dir/README.md" "$root$deb_doc/README.md"

# Install LICENSE (AGPL-3.0-only) and optional LICENSE-COMMERCIAL into the
# Debian doc directory and point `copyright` at both.
install -m644 "$dir/LICENSE" "$root$deb_doc/LICENSE"
if [ -f "$dir/LICENSE-COMMERCIAL" ]; then
    install -m644 "$dir/LICENSE-COMMERCIAL" "$root$deb_doc/LICENSE-COMMERCIAL"
fi
{
    echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
    echo "Upstream-Name: ahk"
    echo "Upstream-Contact: $maintainer"
    echo "Source: $url"
    echo
    echo "Files: *"
    echo "Copyright: Dan Alec <danalec@gmail.com>"
    echo "License: AGPL-3.0-only or Commercial"
    echo " See LICENSE and LICENSE-COMMERCIAL in $deb_doc/."
} > "$root$deb_doc/copyright"

# The changelog of the package has one entry, the one of this release. The
# date is the one of the build, and it is the only thing in the package that
# names a day.
{
    echo "ahk ($VERSION) unstable; urgency=low"
    echo
    echo "  * The package of the release $VERSION, made from the archive of the"
    echo "    release by the workflow of the release."
    echo
    echo " -- $maintainer  $(date -R)"
} | gzip -9n > "$root$deb_doc/changelog.Debian.gz"

size="$(du -sk "$root" | cut -f1)"
mkdir "$root/DEBIAN"
{
    echo "Package: ahk"
    echo "Version: $VERSION"
    echo "Architecture: $deb_arch"
    echo "Maintainer: $maintainer"
    echo "Installed-Size: $size"
    echo "Depends: $deb_depends"
    echo "Recommends: $deb_recommends"
    echo "Section: devel"
    echo "Priority: optional"
    echo "Homepage: $url"
    echo "Description: $synopsis"
    # The long description is a line of the synopsis and lines of text, each
    # one under the next with a space, and a paragraph is separated by a line
    # that holds a dot and nothing else.
    about "$deb_libdir" "$deb_floor" | sed -e 's/^$/./' -e 's/^\(.\)/ \1/'
} > "$root/DEBIAN/control"

# The entry of the menu and the icons of the theme are caches of the desktop,
# and the packages that hold the caches rebuild them when a package that
# carries a file of theirs is unpacked. This is what asks them to.
printf 'interest-noawait desktop-file-utils\ninterest-noawait hicolor-icon-theme\n' \
    > "$root/DEBIAN/triggers"

(
    cd "$root"
    find . -type f ! -path './DEBIAN/*' -print | LC_ALL=C sort | xargs md5sum |
        sed 's|  \./|  |'
) > "$root/DEBIAN/md5sums"

echo ">> building the deb"
# The members of the archive are compressed with xz, and not with the zstd a
# newer dpkg-deb picks on its own: a dpkg older than the one of Debian 12
# cannot read a member of zstd and gives up while unpacking, and a package the
# family cannot read everywhere is a package with a floor nobody promised.
# The members are checked below, because a default that moves is not a
# promise.
if ! dpkg-deb --build --uniform-compression -Zxz --root-owner-group "$root" \
    "$scratch/$name.deb" > "$scratch/dpkg-deb.log" 2>&1; then
    cat "$scratch/dpkg-deb.log"
    fail "dpkg-deb did not build the deb"
fi
for member in control.tar.xz data.tar.xz; do
    ar t "$scratch/$name.deb" | grep -qx "$member" ||
        fail "the deb does not carry $member: a member of another compression is one a dpkg of the floor cannot read"
done

# ---- the rpm
rpm_top="$scratch/rpm"
mkdir -p "$rpm_top/SOURCES" "$rpm_top/SPECS" "$rpm_top/BUILD" \
    "$rpm_top/RPMS" "$rpm_top/SRPMS"
cp "$archive" "$rpm_top/SOURCES/"

# The place of the internal programs is a macro of the family, and the link
# of `/usr/bin` is written from it and not from a guess. The link is relative
# when both places are under `/usr`, which is what the policy of the family
# asks for, and absolute otherwise.
rpm_libexecdir="$(rpmbuild --eval '%{_libexecdir}')"
# The place of the licences is written from `%{_datadir}` and not read from
# `%{_licensedir}`: the second is not defined on every host that carries an
# rpmbuild, and it answers its own name there.
rpm_licensedir="$(rpmbuild --eval '%{_datadir}')/licenses"
rpm_bindir="$(rpmbuild --eval '%{_bindir}')"
echo ">> the libexecdir of the rpm is $rpm_libexecdir, and its licensedir is $rpm_licensedir"
if [ "$rpm_bindir" = /usr/bin ] && [ "$rpm_libexecdir" != "${rpm_libexecdir#/usr/}" ]; then
    rpm_link="../${rpm_libexecdir#/usr/}/ahk/ahk"
else
    rpm_link="$rpm_libexecdir/ahk/ahk"
fi

rpm_doc="/usr/share/doc/ahk"
about "$rpm_libexecdir/ahk" "$rpm_floor" > "$scratch/description"

cat > "$rpm_top/SPECS/ahk.spec" <<EOF
# The spec of the package, written by \`scripts/release/pack-linux.sh\`.
#
# The source is the archive of the release itself, built and smoked by the
# workflow before this spec runs: nothing is compiled here.
%global debug_package %{nil}
# The binary in the package is the one of the archive, byte for byte: the
# scripts that run after the install step of a build would strip the one
# that is not, and a package that alters it is not the archive wrapped.
%global __strip /bin/true
Name:           ahk
Version:        $VERSION
Release:        1%{?dist}
Summary:        $synopsis
License:        AGPL-3.0-only OR LicenseRef-Commercial
URL:            $url
Source0:        $name.tar.gz
# The floor of the binary is the floor of the release, and it is measured
# with \`readelf --dyn-syms\` before this spec is written.
Requires:       $rpm_requires
Recommends:     $rpm_recommends

%description
$(cat "$scratch/description")

%prep
# The directory of the archive is named after the release and the asset, and
# not after the name and the version: the option says which one it is.
%setup -q -n $name

%build
# Nothing is built here: the binary is the one of the release.

%install
# The binary and its helpers live together, and \`/usr/bin/ahk\` is a link:
# the runner looks for the helpers beside the file it was started from.
install -Dm755 ahk %{buildroot}$rpm_libexecdir/ahk/ahk
install -Dm644 helper/ahk-gui.py %{buildroot}$rpm_libexecdir/ahk/helper/ahk-gui.py
install -Dm644 helper/ahk-tray.py %{buildroot}$rpm_libexecdir/ahk/helper/ahk-tray.py
install -Dd %{buildroot}%{_bindir}
ln -s $rpm_link %{buildroot}%{_bindir}/ahk
install -Dm644 share/applications/ahk.desktop %{buildroot}%{_datadir}/applications/ahk.desktop
install -Dd %{buildroot}%{_datadir}/icons
cp -r share/icons/hicolor %{buildroot}%{_datadir}/icons/hicolor
install -Dm644 README.md %{buildroot}$rpm_doc/README.md
install -Dm644 LICENSE %{buildroot}$rpm_licensedir/ahk/LICENSE
if [ -f LICENSE-COMMERCIAL ]; then
    install -Dm644 LICENSE-COMMERCIAL %{buildroot}$rpm_licensedir/ahk/LICENSE-COMMERCIAL
fi

%files
%{_bindir}/ahk
$rpm_libexecdir/ahk/ahk
$rpm_libexecdir/ahk/helper/ahk-gui.py
$rpm_libexecdir/ahk/helper/ahk-tray.py
%{_datadir}/applications/ahk.desktop
%{_datadir}/icons/hicolor/*/apps/ahk.*
%doc $rpm_doc/README.md
%license $rpm_licensedir/ahk/*
EOF

echo ">> building the rpm"
if ! rpmbuild --define "_topdir $rpm_top" --define "dist %{nil}" --target "$rpm_arch" \
    -bb "$rpm_top/SPECS/ahk.spec" > "$scratch/rpmbuild.log" 2>&1; then
    cat "$scratch/rpmbuild.log"
    fail "rpmbuild did not build the rpm"
fi

# ---- the two packages say what they are, and the check reads the package
# and not the intention.
[ "$(dpkg-deb --field "$scratch/$name.deb" Package)" = "ahk" ] ||
    fail "the deb does not say its name"
[ "$(dpkg-deb --field "$scratch/$name.deb" Version)" = "$VERSION" ] ||
    fail "the deb does not say the version of the release"
[ "$(dpkg-deb --field "$scratch/$name.deb" Architecture)" = "$deb_arch" ] ||
    fail "the deb does not say the architecture it was asked for"

# The file is where the name, the version, the release of the package and
# the architecture put it, and the check reads them back from the file.
rpm="$rpm_top/RPMS/$rpm_arch/ahk-$VERSION-1.$rpm_arch.rpm"
[ -f "$rpm" ] || fail "the rpm is not where rpmbuild says it puts it"
set -- $(rpm -qp --qf '%{NAME} %{VERSION} %{RELEASE} %{ARCH}' "$rpm")
[ "$#" -eq 4 ] || fail "the rpm was not built once"
[ "$1" = "ahk" ] || fail "the rpm does not say its name"
[ "$2" = "$VERSION" ] || fail "the rpm does not say the version of the release"
[ "$3" = "1" ] || fail "the rpm says the release $3 and not 1"
[ "$4" = "$rpm_arch" ] || fail "the rpm says the architecture $4 and was asked for $rpm_arch"

# The helpers are beside the binary, and the name of the path is a link to
# the binary: this is what the runner reads, and the package is checked the
# same way.
dpkg-deb --fsys-tarfile "$scratch/$name.deb" > "$scratch/deb.tar"
tar -tf "$scratch/deb.tar" | grep -qx "\.$deb_libdir/helper/ahk-gui.py" ||
    fail "the deb does not carry the helper of the window beside the binary"
tar -tf "$scratch/deb.tar" | grep -qx "\.$deb_libdir/helper/ahk-tray.py" ||
    fail "the deb does not carry the helper of the tray beside the binary"
tar -tvf "$scratch/deb.tar" | grep -Eq " \./usr/bin/ahk -> $deb_libdir/ahk\$" ||
    fail "the deb does not link /usr/bin/ahk to the binary"

# The names of the files of the rpm and, for the ones that are links, what
# they point at.
rpm -qp --qf '[%{FILENAMES} %{FILELINKTOS}\n]' "$rpm" > "$scratch/rpm.files"
grep -qx "$rpm_libexecdir/ahk/helper/ahk-gui.py " "$scratch/rpm.files" ||
    { cat "$scratch/rpm.files"; fail "the rpm does not carry the helper of the window beside the binary"; }
grep -qx "$rpm_libexecdir/ahk/helper/ahk-tray.py " "$scratch/rpm.files" ||
    { cat "$scratch/rpm.files"; fail "the rpm does not carry the helper of the tray beside the binary"; }
grep -qx "/usr/bin/ahk $rpm_link" "$scratch/rpm.files" ||
    { cat "$scratch/rpm.files"; fail "the rpm does not link /usr/bin/ahk to the binary"; }
grep -qx "$rpm_licensedir/ahk/LICENSE " "$scratch/rpm.files" ||
    { cat "$scratch/rpm.files"; fail "the rpm does not carry the licence"; }

# ---- the files of the release, beside the archive they were made of
mv "$scratch/$name.deb" "dist/$name.deb"
mv "$rpm" "dist/$name.rpm"

# The checksum is what a user checks the download against, so it is made
# here, beside the file it describes.
for package in "$name.deb" "$name.rpm"; do
    (cd dist && sha256sum "$package" > "$package.sha256")
done

echo ">> the deb"
dpkg-deb --field "dist/$name.deb" Package Version Architecture Installed-Size Depends Recommends
echo ">> the rpm"
rpm -qp --qf '%{NAME} %{VERSION}-%{RELEASE} %{ARCH}\n' "dist/$name.rpm"
rpm -qp --qf 'Requires: [%{REQUIRES} ]\n' "dist/$name.rpm"
rpm -qp --qf 'Recommends: [%{RECOMMENDS} ]\n' "dist/$name.rpm"
(cd dist && ls -la "$name.deb" "$name.deb.sha256" "$name.rpm" "$name.rpm.sha256")
