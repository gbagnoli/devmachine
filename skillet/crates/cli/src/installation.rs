//! Thin physical-media command adapter.
use super::RootProfileName;
use anyhow::Result;
use std::path::PathBuf;

#[derive(clap::Subcommand, Debug)]
pub(super) enum Commands {
    /// Build a USB-ready live ISO; installation requires confirmation on the server
    Prepare(PrepareArgs),
    /// Download the stock Joey image and assemble a private Combustion bundle
    PrepareJoey {
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        ssh_public_key: PathBuf,
        #[arg(long)]
        release: String,
    },
    /// Prepare Joey Ignition or a Roberto Ignition and firmware bundle
    PreparePi {
        #[arg(value_enum)]
        host: PiHost,
        /// Whole-disk /dev/disk/by-id path as seen by the Pi
        #[arg(long)]
        disk: String,
        /// New output outside version control (.ign file for Joey, directory for Roberto)
        #[arg(long)]
        output: PathBuf,
        /// Operator's Ed25519 public key
        #[arg(long, required_unless_present = "use_fleet_ssh_keys")]
        ssh_public_key: Option<PathBuf>,
        /// Use the shared Butane authorized keys
        #[arg(long, conflicts_with = "ssh_public_key")]
        use_fleet_ssh_keys: bool,
        /// Private file containing a fresh crypt-format bootstrap password hash
        #[arg(long)]
        password_hash_file: PathBuf,
    },
    /// Install Fedora `CoreOS` and Roberto's Pi 4 firmware on a confirmed SSD
    FlashRoberto {
        #[arg(long)]
        bundle: PathBuf,
        /// Same whole-disk by-id path used to prepare the bundle
        #[arg(long)]
        disk: String,
    },
    /// Copy Combustion inputs to a mounted USB or format and populate a selected device
    CopyCombustion {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long, required_unless_present = "disk", conflicts_with = "disk")]
        mount: Option<PathBuf>,
        #[arg(long, required_unless_present = "mount", conflicts_with = "mount")]
        disk: Option<PathBuf>,
    },
    /// Write a verified Joey image to an explicitly confirmed whole disk
    FlashJoey {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        disk: PathBuf,
    },
    /// Enroll the approved signing-authority transition on a fresh installed root
    TpmBootstrap {
        #[arg(long)]
        certificate: PathBuf,
    },
}
#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub(super) enum PiHost {
    Joey,
    Roberto,
}

#[derive(clap::Args, Debug)]
pub(super) struct PrepareArgs {
    host: String,
    /// Stable whole-disk path as seen on the destination server
    #[arg(long)]
    disk: String,
    /// Second whole disk for Donbot's unencrypted mirrored install
    #[arg(long)]
    mirror_disk: Option<String>,
    /// Verified Fedora `CoreOS` `x86_64` live ISO
    #[arg(long)]
    iso: PathBuf,
    /// New private bundle directory, outside version control
    #[arg(long)]
    output: PathBuf,
    #[arg(long, value_enum, default_value_t = RootProfileName::Unencrypted)]
    root_profile: RootProfileName,
    /// Operator's Ed25519 public key, replacing inherited authorized keys
    #[arg(long, required_unless_present = "use_fleet_ssh_keys")]
    ssh_public_key: Option<PathBuf>,
    /// Use the shared Butane authorized keys for both live and installed access
    #[arg(long, conflicts_with = "ssh_public_key")]
    use_fleet_ssh_keys: bool,
    /// Private file containing a fresh crypt-format bootstrap password hash
    #[arg(long)]
    password_hash_file: PathBuf,
    /// Trusted ublue DER signing certificate; mandatory for TPM media
    #[arg(long)]
    mok_certificate: Option<PathBuf>,
}
pub(super) fn dispatch(command: Commands) -> Result<()> {
    use skillet_workstation::installation::microos;
    match command {
        Commands::PrepareJoey {
            output,
            ssh_public_key,
            release,
        } => {
            let source = super::workspace_root()?.join("../microos");
            microos::prepare(
                &source,
                &std::path::absolute(output)?,
                &ssh_public_key,
                &release,
            )?;
            Ok(())
        }
        Commands::PreparePi {
            host,
            disk,
            output,
            ssh_public_key,
            password_hash_file,
            ..
        } => {
            use skillet_workstation::installation::pi::{self, Profile};
            let profile = match host {
                PiHost::Joey => Profile::Joey,
                PiHost::Roberto => Profile::Roberto,
            };
            let output = std::path::absolute(output)?;
            tracing::info!("Compiling private Pi Ignition and preparing selected firmware");
            pi::prepare(&pi::Request {
                profile,
                disk: &disk,
                output: &output,
                public_key: ssh_public_key.as_deref(),
                password_hash: &password_hash_file,
                butane: &super::butane_root()?,
            })?;
            println!("Prepared {} for {disk}", output.display());
            Ok(())
        }
        Commands::FlashRoberto { bundle, disk } => {
            tracing::info!("Verifying the firmware bundle before requesting disk confirmation");
            skillet_workstation::installation::pi::install_roberto(&bundle, &disk)?;
            println!("Installed Fedora CoreOS and Pi 4 firmware on {disk}");
            Ok(())
        }
        Commands::CopyCombustion {
            bundle,
            mount,
            disk,
        } => {
            let media = bundle.join("media");
            if let Some(disk) = disk {
                microos::format_combustion(&media, &disk)?;
            } else if let Some(mount) = mount {
                microos::copy_combustion(&media, &mount)?;
            }
            Ok(())
        }
        Commands::FlashJoey { bundle, disk } => {
            microos::flash(&bundle.join("media"), &disk)?;
            Ok(())
        }
        Commands::Prepare(args) => prepare(&args),
        Commands::TpmBootstrap { certificate } => {
            let verified = skillet_workstation::installation::tpm::bootstrap(&certificate)?;
            println!("TPM bootstrap policy ready; target boot verified: {verified}");
            Ok(())
        }
    }
}

fn prepare(args: &PrepareArgs) -> Result<()> {
    let butane = super::butane_root()?;
    let workspace = super::workspace_root()?;
    let output = std::path::absolute(&args.output)?;
    tracing::info!("Building the private installation bundle");
    let iso =
        skillet_workstation::installation::prepare(&skillet_workstation::installation::Request {
            host: &args.host,
            disk: &args.disk,
            mirror_disk: args.mirror_disk.as_deref(),
            root_profile: args.root_profile.policy(),
            iso: &args.iso,
            output: &output,
            public_key: args.ssh_public_key.as_deref(),
            password_hash: &args.password_hash_file,
            mok_certificate: args.mok_certificate.as_deref(),
            butane: &butane,
            workspace: &workspace,
        })?;
    println!("Prepared {}\nTransfer the destination Ignition over SSH to the live server, then run: sudo /var/usrlocal/bin/skillet-install /path/to/destination.ign\nNo block device was written.", iso.display());
    Ok(())
}

#[cfg(test)]
#[path = "installation/tests.rs"]
mod tests;
