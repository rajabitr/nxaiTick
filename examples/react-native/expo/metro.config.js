// Lets Metro bundle the packages of this repository (not on npm yet) from ../../../packages, and
// makes them use this app's React and React Native, never a second copy.
const path = require('node:path');
const { getDefaultConfig } = require('expo/metro-config');

const app = __dirname;
const packages = path.resolve(app, '../../../packages');
const config = getDefaultConfig(app);

config.watchFolders = [packages];
config.resolver.nodeModulesPaths = [path.join(app, 'node_modules')];
config.resolver.disableHierarchicalLookup = true;
config.resolver.extraNodeModules = {
  '@nxai/tick': path.join(packages, 'tick'),
  '@nxai/tick-react': path.join(packages, 'tick-react'),
  '@nxai/tick-react-native': path.join(packages, 'tick-react-native'),
};
// The packages declare their entry points in "exports" (`@nxai/tick-react/sync`, `@nxai/tick/feeds/binance`).
config.resolver.unstable_enablePackageExports = true;

module.exports = config;
