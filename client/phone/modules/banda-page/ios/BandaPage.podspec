# The page's files are copied by `client/phone/scripts/page.sh` before
# the pods are installed, into `page/`: no build goes on without them.
unless File.file?(File.join(__dir__, 'page', 'index.html'))
  raise 'The page is not in the app: run client/phone/scripts/page.sh first.'
end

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
  s.resource_bundles = { 'BandaPage' => ['page'] }
  s.frameworks = 'WebKit'
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES' }
end
