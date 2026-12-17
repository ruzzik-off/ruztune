require 'fileutils'
require 'yaml'

Dir.chdir(File.expand_path('../../gen/apple', __dir__)) do
  project = YAML.load_file('project.yml')
  target = project.fetch('targets').fetch('ruztune_iOS')
  properties = target.fetch('info').fetch('properties')
  properties['UIBackgroundModes'] = ['audio']
  properties['NSAppTransportSecurity'] = {
    'NSAllowsLocalNetworking' => true,
    'NSAllowsArbitraryLoadsInMedia' => true
  }
  target.fetch('settings').fetch('base')['SWIFT_VERSION'] = '5.0'
  %w[AVFoundation MediaPlayer WebKit].each do |name|
    sdk = { 'sdk' => "#{name}.framework" }
    target.fetch('dependencies') << sdk unless target['dependencies'].include?(sdk)
  end

  # CI supplies libapp.a directly, without the Tauri CLI's live build server.
  target.fetch('preBuildScripts').reject! { |step| step['name'] == 'Build Rust Code' }
  FileUtils.cp(Dir[File.join(__dir__, '*.swift')], 'Sources')
  File.write('project.yml', YAML.dump(project))
end
