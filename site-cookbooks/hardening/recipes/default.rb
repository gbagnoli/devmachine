# frozen_string_literal: true

group "syslog" if platform?('ubuntu')

include_recipe "os-hardening"
include_recipe "ssh-hardening::server"
include_recipe "ssh-hardening::client"

edit_resource(:template, "/etc/ssh/sshd_config") do
  verify "/usr/sbin/sshd -t -f %{path}"
end

edit_resource(:template, "/etc/ssh/ssh_config") do
  verify "/usr/bin/ssh -G -F %{path} localhost"
end
