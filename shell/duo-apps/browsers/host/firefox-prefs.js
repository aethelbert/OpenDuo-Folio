// duo2-os: look in the system's folder of extensions (scope 8) at every start. Debian's Firefox
// looks only when it is updated or a profile is new, so a profile from before would miss a start.
pref("extensions.startupScanScopes", 8);
