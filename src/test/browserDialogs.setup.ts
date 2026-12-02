// happy-dom 21 no longer provides the browser's blocking dialogs. The app calls
// window.alert and window.confirm inside the Tauri webview, where they exist, so
// tests that spy on them need the methods to be there first.
if (typeof window !== "undefined") {
  window.alert ??= () => {};
  window.confirm ??= () => false;
  window.prompt ??= () => null;
}
