Pod::Spec.new do |s|
  s.name = 'BandaLink'
  s.version = '0.0.0'
  s.summary = 'The link to a machine of Banda, for the phone\'s frame'
  s.homepage = 'https://banda.so'
  s.license = 'Apache-2.0'
  s.author = 'Banda'
  s.platforms = { :ios => '15.1' }
  s.source = { :git => '' }
  s.static_framework = true
  s.dependency 'ExpoModulesCore'
  # `prebuilt/` is made by `client/phone/scripts/link-ios.sh`, on a Mac.
  s.source_files = '*.swift', 'prebuilt/*.swift'
  s.vendored_frameworks = 'prebuilt/BandaLinkFFI.xcframework'
  s.frameworks = 'SystemConfiguration', 'Security', 'Network'
  s.libraries = 'resolv'
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES' }
end
