// The part of react-native-webview this package uses, for the build only. The application
// installs react-native-webview, whose own types it then sees.
declare module 'react-native-webview' {
  import type { ComponentType } from 'react';
  export const WebView: ComponentType<any>;
}
