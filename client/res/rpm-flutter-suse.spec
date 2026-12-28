Name:       raildesk
Version:    1.4.1
Release:    0
Summary:    RPM package
License:    GPL-3.0
URL:        https://example.com
Vendor:     raildesk <info@example.com>
Requires:   gtk3 libxcb1 xdotool libXfixes3 alsa-utils libXtst6 libva2 pam gstreamer-plugins-base gstreamer-plugin-pipewire
Recommends: libayatana-appindicator3-1
Provides:   libdesktop_drop_plugin.so()(64bit), libdesktop_multi_window_plugin.so()(64bit), libfile_selector_linux_plugin.so()(64bit), libflutter_custom_cursor_plugin.so()(64bit), libflutter_linux_gtk.so()(64bit), libscreen_retriever_plugin.so()(64bit), libtray_manager_plugin.so()(64bit), liburl_launcher_linux_plugin.so()(64bit), libwindow_manager_plugin.so()(64bit), libwindow_size_plugin.so()(64bit), libtexture_rgba_renderer_plugin.so()(64bit)

# https://docs.fedoraproject.org/en-US/packaging-guidelines/Scriptlets/

%description
The best open-source remote desktop client software, written in Rust.

%prep
# we have no source, so nothing here

%build
# we have no source, so nothing here

# %global __python %{__python3}

%install

mkdir -p "%{buildroot}/usr/share/raildesk" && cp -r ${HBB}/flutter/build/linux/x64/release/bundle/* -t "%{buildroot}/usr/share/raildesk"
mkdir -p "%{buildroot}/usr/bin"
install -Dm 644 $HBB/res/raildesk.service -t "%{buildroot}/usr/share/raildesk/files"
install -Dm 644 $HBB/res/raildesk.desktop -t "%{buildroot}/usr/share/raildesk/files"
install -Dm 644 $HBB/res/raildesk-link.desktop -t "%{buildroot}/usr/share/raildesk/files"
install -Dm 644 $HBB/res/128x128@2x.png "%{buildroot}/usr/share/icons/hicolor/256x256/apps/raildesk.png"
install -Dm 644 $HBB/res/scalable.svg "%{buildroot}/usr/share/icons/hicolor/scalable/apps/raildesk.svg"

%files
/usr/share/raildesk/*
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
ln -sf /usr/share/raildesk/raildesk /usr/bin/raildesk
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
    rm /usr/bin/raildesk || true
    rmdir /usr/lib/raildesk || true
    rmdir /usr/local/raildesk || true
    rmdir /usr/share/raildesk || true
    rm /usr/share/applications/raildesk.desktop || true
    rm /usr/share/applications/raildesk-link.desktop || true
    update-desktop-database
  ;;
  1)
    # for upgrade
    rmdir /usr/lib/raildesk || true
    rmdir /usr/local/raildesk || true
  ;;
esac
