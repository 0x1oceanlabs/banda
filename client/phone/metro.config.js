// Expo's Metro configuration. The contract and the core are read where
// they lie in the repository. The core's bindings name React, and would
// take the window's from their own folder: every "react" in the bundle is
// the frame's one, which React Native pins.
const { getDefaultConfig } = require("expo/metro-config")

const config = getDefaultConfig(__dirname)
const own = /^react(\/.*)?$/
config.resolver.resolveRequest = (context, name, platform) =>
  context.resolveRequest(
    own.test(name) ? { ...context, originModulePath: __filename } : context,
    name,
    platform
  )

module.exports = config
