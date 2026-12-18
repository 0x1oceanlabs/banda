Pod::Spec.new do |s|
  s.name = 'BandaPage'
  s.version = '0.0.0'
  s.summary = 'The page of Banda in the phone\'s frame'
  s.homepage = 'https://banda.so'
  s.license = 'Apache-2.0'
  s.author = 'Banda'
  s.platforms = { :ios => '15.1' }
  s.source = { :git => '' }
  s.static_framework = true
  s.dependency 'ExpoModulesCore'
  s.source_files = '*.swift'
  # `page/` is copied in by `client/phone/scripts/page.sh`.
  s.resource_bundles = { 'BandaPage' => ['page'] }
  s.frameworks = 'WebKit'
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES' }
end
