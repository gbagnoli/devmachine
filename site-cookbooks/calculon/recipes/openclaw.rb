container = "openclaw-#{node["user"]["login"]}"
domain = node["calculon"]["www"]["openclaw_domain"]

systemd_unit "#{container}.service" do
  action %i{stop mask}
end

execute "remove OpenClaw container" do
  command ["/usr/bin/podman", "rm", "--force", "--ignore", container]
  only_if ["/usr/bin/podman", "container", "exists", container]
end

podman_container container do
  config({})
  action :delete
end

return if domain.nil?

calculon_www_link "Openclaw" do
  category "Apps"
  url "https://#{domain}/"
end

podman_nginx_vhost domain do
  server_name domain
  cloudflare true
  upstream_address node["calculon"]["network"]["containers"]["ipv4"]["addr"]
  upstream_port node["calculon"]["openclaw"]["port"]
  oauth2_proxy(
    emails: node["calculon"]["openclaw"]["secrets"]["emails"],
    port: 4202
  )
end
