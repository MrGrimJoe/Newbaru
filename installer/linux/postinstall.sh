#!/bin/sh
# Runs after the package is installed or upgraded. Package scripts are not
# interactive, so unlike install.sh this only prints the manual step for the
# VS Code extension. Must never fail the install.
command -v update-mime-database >/dev/null 2>&1 && update-mime-database /usr/share/mime >/dev/null 2>&1
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications >/dev/null 2>&1
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1
if command -v code >/dev/null 2>&1; then
  echo "nbaru: VS Code detected. Install the Newbaru extension with:"
else
  echo "nbaru: to use the Newbaru VS Code extension, install it with:"
fi
echo "         code --install-extension /usr/share/nbaru/newbaru-extension.vsix"
echo "nbaru: run 'nbaru doctor' to check your setup."
exit 0
