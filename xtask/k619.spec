%global debug_package %{nil}
%global _build_id_links none

Name: open-redragon-k619
Version: %{k619_version}
Release: 1
Summary: Unofficial Redragon K619-RGB configuration utility and CLI
License: Apache-2.0
Requires: gtk4 >= 4.14
Recommends: xdg-desktop-portal

%description
Configure the Redragon K619-RGB keyboard with a desktop application or k619ctl.

%install
mkdir -p "%{buildroot}"
cp -a "$K619_STAGE/usr" "%{buildroot}/"

%files
%defattr(-,root,root,-)
/usr/bin/%{name}
/usr/bin/k619ctl
/usr/lib/udev/rules.d/70-k619.rules
/usr/share/applications/%{name}.desktop
/usr/share/icons/hicolor/scalable/apps/%{name}.svg
%dir /usr/share/doc/%{name}
%doc /usr/share/doc/%{name}/README*.md
%doc /usr/share/doc/%{name}/app
%license /usr/share/doc/%{name}/LICENSE
%license /usr/share/doc/%{name}/licenses
