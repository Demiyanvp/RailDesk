Name:       raildesk
Version:    1.1.9
Release:    0
Summary:    RPM package
License:    GPL-3.0
Requires:   gtk3 libxcb1 xdotool libXfixes3 alsa-utils libXtst6 libva2 pam gstreamer-plugins-base gstreamer-plugin-pipewire
Recommends: libayatana-appindicator3-1

# https://docs.fedoraproject.org/en-US/packaging-guidelines/Scriptlets/

%description
The best open-source remote desktop client software, written in Rust.

%prep
# we have no source, so nothing here

%build
# we have no source, so nothing here

%global __python %{__python3}

%install
mkdir -p %{buildroot}/usr/bin/
mkdir -p %{buildroot}/usr/share/raildesk/
mkdir -p %{buildroot}/usr/share/raildesk/files/
mkdir -p %{buildroot}/usr/share/icons/hicolor/256x256/apps/
mkdir -p %{buildroot}/usr/share/icons/hicolor/scalable/apps/
install -m 755 $HBB/target/release/raildesk %{buildroot}/usr/bin/raildesk
install $HBB/libsciter-gtk.so %{buildroot}/usr/share/raildesk/libsciter-gtk.so
install $HBB/res/raildesk.service %{buildroot}/usr/share/raildesk/files/
install $HBB/res/128x128@2x.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/raildesk.png
install $HBB/res/scalable.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/raildesk.svg
install $HBB/res/raildesk.desktop %{buildroot}/usr/share/raildesk/files/
install $HBB/res/raildesk-link.desktop %{buildroot}/usr/share/raildesk/files/

%files
/usr/bin/raildesk
/usr/share/raildesk/libsciter-gtk.so
/usr/share/raildesk/files/raildesk.service
/usr/share/icons/hicolor/256x256/apps/raildesk.png
/usr/share/icons/hicolor/scalable/apps/raildesk.svg
/usr/share/raildesk/files/raildesk.desktop
/usr/share/raildesk/files/raildesk-link.desktop

%changelog
# let's skip this for now

%pre
# can do something for centos7
case "$1" in
  1)
    # for install
  ;;
  2)
    # for upgrade
    systemctl stop raildesk || true
  ;;
esac

%post
cp /usr/share/raildesk/files/raildesk.service /etc/systemd/system/raildesk.service
cp /usr/share/raildesk/files/raildesk.desktop /usr/share/applications/
cp /usr/share/raildesk/files/raildesk-link.desktop /usr/share/applications/
systemctl daemon-reload
systemctl enable raildesk
systemctl start raildesk
update-desktop-database

%preun
case "$1" in
  0)
    # for uninstall
    systemctl stop raildesk || true
    systemctl disable raildesk || true
    rm /etc/systemd/system/raildesk.service || true
  ;;
  1)
    # for upgrade
  ;;
esac

%postun
case "$1" in
  0)
    # for uninstall
    rm /usr/share/applications/raildesk.desktop || true
    rm /usr/share/applications/raildesk-link.desktop || true
    update-desktop-database
  ;;
  1)
    # for upgrade
  ;;
esac
