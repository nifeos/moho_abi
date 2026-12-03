//! A package manager whose `install` verb holds the network and whose `list` verb does not.

use moho_abi::grant::*;

fn main() {
    let package_manager = Manifest {
        program_argument: ProgramArgumentDeclaration::Forbidden,
        memory_grant: MemoryGrantDeclaration::Forbidden,
        file: FileGrantDeclaration::Forbidden,
        directory: DirectoryGrantDeclaration::Forbidden,
        short_options: NO_SHORT_OPTIONS,
        output: OutputDeclaration::Bytes,
        input: InputDeclaration::Forbidden,
        reports: true,
        interruptible: false,
        clock: false,
        domain: false,
        configuration: false,
        entropy: false,
        network: true,
        machine_statistics: false,
        job_budget: false,
        reboot: false,
        sync: false,
        installer: false,
        catalog: true,
        index_store: IndexStoreDeclaration::Forbidden,
        activation_directory: false,
        console_input: false,
        startup: StartupContract::Std,
    };
    let verbs = [
        VerbGrant {
            verb: Verb::new(b"list"),
            authorities: ManifestAuthorities::CATALOG,
        },
        VerbGrant {
            verb: Verb::new(b"install"),
            authorities: ManifestAuthorities::CATALOG.union(ManifestAuthorities::NETWORK),
        },
    ];
    // The manifest agrees with itself, and the table names only what the manifest declares.
    assert_eq!(package_manager.check(&verbs), Ok(()));

    let list = narrow_by_verb(&package_manager, &verbs, Some(b"list"));
    assert!(list.catalog && !list.network);
    let install = narrow_by_verb(&package_manager, &verbs, Some(b"install"));
    assert!(install.catalog && install.network);

    // A word that is no verb in the table keeps none of the verb-chosen fields, and neither does an
    // empty table.
    let unknown = narrow_by_verb(&package_manager, &verbs, Some(b"remove"));
    assert!(!unknown.catalog && !unknown.network);
    let no_table = narrow_by_verb(&package_manager, &[], Some(b"install"));
    assert!(!no_table.catalog && !no_table.network);

    // The program finds its network client at the slot its spawner placed it in.
    assert_eq!(NETWORK_SLOT, 10);
}
