# Project Migration: Electron to Tauri 2.x

## Objective

Migrate the existing **12rew desktop application** from Electron to **Tauri 2.x**, replacing the Electron framework and runtime with Tauri's Rust-based architecture.

This is an architectural migration, not a redesign or complete rewrite.

The primary goals are:

* Significantly reduce application bundle size.
* Reduce memory and CPU consumption.
* Improve startup performance.
* Improve application security.
* Use native operating system capabilities.
* Retain the existing application functionality and user experience.
* Deliver production-ready installers for macOS, Windows and Linux.

## 1. Initial Repository Assessment

Before making any changes, thoroughly inspect the existing project.

Identify:

* Current Electron version and architecture.
* Frontend framework and dependencies.
* Main process implementation.
* Renderer process implementation.
* IPC communication mechanisms.
* Node.js APIs and native modules.
* File system operations.
* Application configuration and environment variables.
* Background processes and workers.
* Native OS integrations.
* Window management and lifecycle.
* Notifications, menus, tray icons and shortcuts.
* Existing build, packaging and release pipelines.
* Automated tests and test coverage.

Produce an Electron-to-Tauri migration assessment documenting:

1. Components that can be reused.
2. Components that require modification.
3. Electron-specific APIs that need replacement.
4. Node.js dependencies that need replacement.
5. Features requiring Rust implementations.
6. Potential compatibility risks.

Do not start implementation until the existing architecture is understood.

## 2. Target Architecture

Adopt the following architecture:

* **Desktop framework:** Tauri 2.x
* **Backend:** Rust
* **Frontend:** Retain the existing frontend technology.
* **Communication:** Tauri Commands and Events.
* **Operating system integration:** Tauri plugins and native Rust APIs.
* **Security:** Tauri capabilities and permissions.
* **Packaging:** Tauri bundler.

Avoid unnecessary frontend rewrites.

The target architecture should follow clear separation of responsibilities:

Frontend:

* UI rendering.
* Application state.
* User interactions.
* Client-side validation.
* Presentation logic.

Rust backend:

* File system operations.
* Native OS integration.
* Background processing.
* System-level operations.
* Secure application services.
* Long-running tasks.

Communication:

* Typed command interfaces.
* Event-driven communication.
* Structured request and response models.
* Consistent error handling.

## 3. Electron API Migration

Identify and replace every Electron-specific dependency.

Use appropriate Tauri equivalents.

| Electron                     | Tauri equivalent                            |
| :--------------------------- | :------------------------------------------ |
| BrowserWindow                | WebviewWindow                               |
| ipcMain.handle               | Tauri Commands                              |
| ipcRenderer.invoke           | invoke()                                    |
| ipcMain / ipcRenderer events | Tauri Events                                |
| app.getPath()                | path plugin                                 |
| dialog                       | dialog plugin                               |
| shell                        | shell plugin                                |
| clipboard                    | clipboard-manager plugin                    |
| Notification                 | notification plugin                         |
| Menu                         | Native menu APIs                            |
| Tray                         | TrayIcon                                    |
| globalShortcut               | global-shortcut plugin                      |
| autoUpdater                  | updater plugin                              |
| electron-store               | Store plugin or suitable persistent storage |
| contextBridge                | Tauri command and capability boundaries     |
| app lifecycle                | Tauri application lifecycle                 |

Important:

* Do not introduce Node.js or Electron runtime dependencies into the production application.
* Do not expose unrestricted filesystem or shell access to the frontend.
* Use Rust implementations where plugins are insufficient.
* Verify plugin availability and compatibility with the selected Tauri version.

## 4. Frontend Migration

Preserve the existing UI as closely as possible.

Requirements:

* Retain existing components and styling.
* Preserve navigation and routing.
* Preserve keyboard shortcuts and interactions.
* Preserve application state management.
* Preserve responsive layouts.
* Maintain existing accessibility.
* Remove Electron-specific frontend integrations.
* Replace Electron IPC calls with Tauri APIs.
* Avoid unnecessary changes to frontend dependencies.

Do not introduce React, TypeScript or another framework if the existing project does not use them.

## 5. Rust Backend Implementation

Create a clean Rust backend with modular responsibilities.

Suggested structure:

src-tauri/\
src/\
main.rs\
lib.rs\
commands/\
services/\
models/\
events/\
errors/\
platform/\
utils/\
capabilities/\
icons/\
permissions/\
Cargo.toml\
tauri.conf.json

Requirements:

* Use strongly typed Rust models.
* Implement reusable service layers.
* Implement structured error handling.
* Avoid blocking the main application thread.
* Use asynchronous operations where appropriate.
* Implement safe resource management.
* Keep platform-specific implementations isolated.
* Follow Rust ownership and concurrency best practices.

## 6. Security

Implement Tauri's security model properly.

Requirements:

* Configure restrictive capability permissions.
* Follow least-privilege principles.
* Restrict filesystem access to necessary directories.
* Avoid unrestricted shell execution.
* Validate all frontend-to-backend inputs.
* Prevent command injection.
* Secure inter-process communication.
* Avoid exposing secrets in frontend code.
* Review Content Security Policy.
* Audit Rust dependencies.
* Avoid unnecessary plugins and permissions.

## 7. Native Desktop Experience

Ensure the application feels native on all supported operating systems.

### macOS

* Native window behaviour.
* macOS application menu.
* Dock integration.
* Menu bar integration where applicable.
* Native file dialogs.
* macOS notifications.
* Keyboard shortcuts.
* Proper application lifecycle.
* Universal Apple Silicon and Intel support where practical.

### Windows

* Native window behaviour.
* System tray integration where applicable.
* Windows notifications.
* Native dialogs.
* Keyboard shortcuts.
* Windows installer.
* Proper application lifecycle.

### Linux

* Native window behaviour.
* Desktop integration.
* System tray where supported.
* Native dialogs where supported.
* AppImage and Debian/RPM packaging where applicable.

Do not implement platform-specific features using fragile workarounds when proper native APIs exist.

## 8. Performance Optimisation

Optimise the application for desktop usage.

Focus on:

* Fast application startup.
* Reduced memory consumption.
* Reduced CPU usage.
* Efficient event handling.
* Lazy loading where appropriate.
* Efficient background processing.
* Minimal runtime dependencies.
* Optimised production builds.
* Avoiding unnecessary frontend re-rendering.

Compare the Electron and Tauri versions where measurable.

## 9. Testing and Validation

Migrate and retain existing automated tests wherever possible.

Implement:

* Frontend unit tests.
* Rust unit tests.
* Integration tests.
* IPC command tests.
* UI automation tests.
* Application startup tests.
* File system permission tests.
* Cross-platform validation.
* Installer validation.

Use the existing test framework where practical.

Do not remove existing tests simply because the underlying framework has changed.

## 10. Build and Release

Configure production-ready builds.

Required targets:

| Platform | Distribution            |
| :------- | :---------------------- |
| macOS    | .dmg and .app           |
| Windows  | .msi and/or .exe        |
| Linux    | .deb, .rpm and AppImage |

Configure:

* Application identifier.
* Version management.
* Application icons.
* Product metadata.
* Code signing.
* macOS notarisation.
* Windows signing where applicable.
* Update infrastructure.
* Release automation.
* CI/CD workflows.

Preserve the existing application identity and update compatibility where possible. Explicitly document any unavoidable breaking changes.

## 11. Migration Execution Strategy

Execute the migration in controlled phases.

**Phase 1 – Discovery**

* Inspect repository.
* Document architecture.
* Identify migration risks.
* Establish baseline functionality and performance.

**Phase 2 – Tauri Foundation**

* Initialise Tauri 2.x.
* Configure Rust backend.
* Configure frontend integration.
* Establish development and production builds.

**Phase 3 – Backend Migration**

* Migrate Electron main-process functionality.
* Implement Rust commands and services.
* Replace Electron IPC.

**Phase 4 – Frontend Migration**

* Replace Electron APIs.
* Preserve UI and application behaviour.
* Implement Tauri communication.

**Phase 5 – Native Integration**

* Implement menus, notifications, dialogs, tray and shortcuts.
* Implement platform-specific integrations.

**Phase 6 – Testing**

* Execute automated tests.
* Validate all existing features.
* Resolve regressions.

**Phase 7 – Packaging**

* Generate installers.
* Validate installation and uninstallation.
* Validate application lifecycle and upgrades.

**Phase 8 – Cleanup**

* Remove Electron dependencies.
* Remove obsolete scripts and configurations.
* Remove unused Node.js modules.
* Update documentation.

## 12. Acceptance Criteria

The migration is complete only when:

1. The application builds and runs successfully using Tauri.
2. Electron is completely removed from the production runtime.
3. All existing application features continue working.
4. The existing UI and UX are preserved.
5. All required native integrations work.
6. Security permissions are appropriately restricted.
7. Automated tests pass.
8. macOS, Windows and Linux builds are validated.
9. Installers are generated successfully.
10. Documentation is updated.
11. No critical regressions remain.

## 13. Important Development Instructions

* Work directly within the existing repository.
* Do not create a separate demonstration application.
* Do not blindly replace files or rewrite working functionality.
* Do not remove existing features.
* Do not introduce unnecessary dependencies.
* Follow the existing coding conventions.
* Keep changes incremental and reviewable.
* Build and test after each major migration phase.
* Fix compilation errors before moving to subsequent phases.
* Document architectural decisions.
* Never claim a feature is migrated until it has been tested.

## 14. Git Workflow and Version Control Strategy

Implement a structured Git workflow for development, testing, building and releasing the Tauri application.

### 14.1 Branching Strategy

Use the following branching model:

| Branch      | Purpose                     |
| :---------- | :-------------------------- |
| `main`      | Production-ready code       |
| `develop`   | Integration and development |
| `feature/*` | New functionality           |
| `bugfix/*`  | Bug fixes                   |
| `hotfix/*`  | Urgent production fixes     |
| `release/*` | Release preparation         |

Requirements:

* Protect `main` and `develop`.
* Require successful CI checks before merging.
* Use pull requests for feature integration.
* Run automated tests on every pull request.
* Prevent accidental releases from development branches.
* Use conventional commit messages.
* Keep the Git history clean and traceable.

Suggested commit format:

`feat: add clipboard history search`

`fix: resolve application startup issue`

`refactor: migrate filesystem service to rust`

`build: configure tauri production packaging`

`ci: add multi-platform release workflow`

### 14.2 Semantic Versioning

Use semantic versioning:

`MAJOR.MINOR.PATCH`

Examples:

* `v1.0.0` – Initial Tauri production release.
* `v1.1.0` – New functionality.
* `v1.1.1` – Bug fixes.
* `v2.0.0` – Breaking changes.

Requirements:

* Maintain a single authoritative application version.
* Keep `tauri.conf.json`, frontend metadata and Rust package versions synchronised where required.
* Automate version validation.
* Create Git tags for production releases.
* Never publish a release without a corresponding Git tag.
* Prevent duplicate version releases.

### 14.3 GitHub Actions CI Pipeline

Create the following GitHub Actions workflows:

`.github/workflows/`

* `ci.yml` – Pull request and branch validation.
* `build.yml` – Cross-platform application builds.
* `release.yml` – Production release automation.
* `release-draft.yml` – Optional manual release preparation.

**CI workflow triggers:**

* Pull requests targeting `main` and `develop`.
* Pushes to `develop`.
* Pushes to `main`.

**CI execution steps:**

1. Checkout source code.
2. Install required Rust toolchain.
3. Install Node.js and the existing frontend package manager.
4. Install Tauri system dependencies.
5. Restore dependency caches.
6. Run frontend linting.
7. Run frontend unit tests.
8. Run Rust formatting checks.
9. Run Rust linting using Clippy.
10. Run Rust unit tests.
11. Build the Tauri application.
12. Upload build artifacts where appropriate.
13. Publish test results.

Use GitHub Actions runners for:

* macOS.
* Windows.
* Ubuntu Linux.

Use appropriate platform-specific build dependencies.

### 14.4 Automated Release Workflow

A production release must be triggered by a Git tag matching:

`v*.*.*`

Example:

`git tag v1.0.0`\
`git push origin v1.0.0`

The release workflow must automatically:

1. Validate the Git tag.
2. Validate application version consistency.
3. Checkout the exact tagged commit.
4. Install platform-specific dependencies.
5. Build production frontend assets.
6. Compile the Rust backend.
7. Package the application for all supported platforms.
8. Sign application update artifacts.
9. Generate updater signature files.
10. Generate release metadata.
11. Create a GitHub Release.
12. Upload all installation packages.
13. Upload automatic update artifacts.
14. Publish the updater manifest.
15. Verify that release assets are available.

### 14.5 Release Build Matrix

Build the following targets:

| Operating system | Architecture        | Distribution         |
| :--------------- | :------------------ | :------------------- |
| macOS            | Apple Silicon ARM64 | DMG / APP            |
| macOS            | Intel x86_64        | DMG / APP            |
| Windows          | x64                 | MSI / NSIS EXE       |
| Linux            | x86_64              | AppImage / DEB / RPM |

Support additional architectures where practical.

Use separate platform-specific signing and packaging configurations.

Ensure all release artifacts are generated from the same tagged source commit.

### 14.6 GitHub Release Management

Use GitHub Releases as the initial distribution and update source.

Requirements:

* Generate release notes from commits or pull requests.
* Include application version and release date.
* Categorise changes into features, fixes and breaking changes.
* Upload platform-specific installers.
* Upload signed update bundles.
* Publish updater metadata.
* Keep previous releases accessible.
* Ensure release assets are not accidentally deleted or overwritten.

Use a draft release or equivalent controlled publication process so that all required assets and updater metadata are verified before users are notified of an update.

---

## 15. Automatic Application Updates – Mandatory

Implement a fully functional automatic update mechanism using the official **Tauri 2.x updater plugin**.

Automatic updates are a core production requirement, not an optional enhancement.

### 15.1 Update Architecture

Use the following architecture:

* Tauri 2.x updater plugin.
* GitHub Releases as the update distribution endpoint.
* Signed update bundles.
* Public verification key embedded in the application.
* Private signing key securely stored in GitHub Actions secrets.
* Release-specific update metadata.
* Application-level update checking and installation.

The update architecture must work independently of the development environment.

### 15.2 Signing and Security

Configure Tauri's updater signing mechanism.

Requirements:

* Generate the updater signing key pair.
* Store the private signing key securely in GitHub repository secrets.
* Store the signing password securely where configured.
* Never commit private keys or signing passwords.
* Embed only the public verification key in the application configuration.
* Generate a signature for every applicable update artifact.
* Reject unsigned or incorrectly signed updates.
* Verify update metadata and artifact integrity.
* Ensure update downloads use HTTPS.
* Do not disable signature validation to make updates work.

Use environment variables such as:

* `TAURI_SIGNING_PRIVATE_KEY`
* `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

Use the exact variable names and configuration supported by the selected Tauri updater tooling.

### 15.3 Tauri Updater Configuration

Configure the official updater plugin and application configuration.

Requirements:

* Configure the updater public key.
* Configure the update endpoint.
* Configure supported target platforms.
* Configure update metadata.
* Configure the updater plugin permissions.
* Configure appropriate updater capabilities.
* Ensure the update endpoint is reachable by installed production applications.

Use the current Tauri 2.x configuration schema and official documentation.

Do not invent configuration properties or use deprecated Tauri 1.x APIs.

### 15.4 Update Distribution

Use a versioned release endpoint backed by GitHub Releases.

The release pipeline must generate and publish the appropriate update manifest, such as `latest.json`, containing:

* Release version.
* Release publication date.
* Release notes.
* Platform-specific download URLs.
* Platform-specific artifact signatures.

The manifest must reference the correct signed artifacts for each supported operating system and architecture.

Do not publish a manifest pointing to missing, unsigned or incomplete assets.

Keep the update manifest and its referenced artifacts consistent.

### 15.5 Application Update Behaviour

Implement an update service in the application.

Expected behaviour:

1. Check for updates automatically when the application starts.
2. Check periodically while the application is running.
3. Provide a manual Check for Updates option.
4. Compare the installed version with the latest available version.
5. Display the available version and release notes.
6. Allow users to download the update.
7. Show download progress.
8. Verify the update signature.
9. Install the update safely.
10. Prompt for application restart when required.
11. Restart and launch the updated application.
12. Display an appropriate result or error message.

Avoid excessive update checks.

Make update checking configurable, with sensible defaults.

### 15.6 Update User Interface

Provide a professional update experience consistent with the existing application design.

Include:

* Current application version.
* Latest available version.
* Update availability status.
* Release notes.
* Download progress indicator.
* Install and restart action.
* Up-to-date confirmation.
* Update failure notification.
* Retry option.

Add an About section containing:

* Application name.
* Installed version.
* Check for Updates action.
* Update status.

Do not interrupt the user unnecessarily with forced updates.

Support graceful handling of network failures and unavailable update servers.

### 15.7 Update Compatibility and Rollback

Implement safe update behaviour.

Requirements:

* Never install an update with an invalid signature.
* Never install an incompatible platform build.
* Do not overwrite user data during updates.
* Preserve application preferences and configuration.
* Preserve existing local databases and user files.
* Handle interrupted downloads.
* Handle application restart failures gracefully.
* Retain access to previous GitHub releases for manual recovery.

Document the recovery procedure if an update fails.

Do not assume that Tauri provides automatic application rollback; implement and test an appropriate recovery strategy for each supported operating system.

### 15.8 Update Testing

Automatic updates must be tested end-to-end.

Test scenarios:

1. Fresh installation of version 1.0.0.
2. Release version 1.0.1.
3. Detect version 1.0.1 from version 1.0.0.
4. Download the update.
5. Verify the update signature.
6. Install and restart.
7. Confirm the application runs version 1.0.1.
8. Confirm user data is preserved.
9. Confirm no update is offered when already on the latest version.
10. Confirm invalid signatures are rejected.
11. Confirm unavailable endpoints are handled gracefully.
12. Confirm unsupported platforms receive no incompatible update.
13. Confirm a failed update does not silently corrupt the installation.

Test the update mechanism on actual installed application packages, not just development builds.

---

## 16. GitHub Actions Secrets and Repository Configuration

Document all required GitHub repository secrets and variables.

Suggested secrets:

| Secret                               | Purpose                          |
| :----------------------------------- | :------------------------------- |
| `TAURI_SIGNING_PRIVATE_KEY`          | Signs application updates        |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Protects the updater private key |
| `APPLE_CERTIFICATE`                  | macOS signing certificate        |
| `APPLE_CERTIFICATE_PASSWORD`         | macOS certificate password       |
| `APPLE_SIGNING_IDENTITY`             | Apple Developer signing identity |
| `APPLE_ID`                           | Apple notarisation account       |
| `APPLE_PASSWORD`                     | App-specific password            |
| `APPLE_TEAM_ID`                      | Apple Developer Team ID          |
| `WINDOWS_CERTIFICATE`                | Windows code-signing certificate |
| `WINDOWS_CERTIFICATE_PASSWORD`       | Windows certificate password     |

Configure only the secrets required for the actual distribution strategy.

Use GitHub Actions permissions with least privilege.

Never expose signing secrets in logs, build artifacts or application binaries.

Use protected GitHub environments for production releases where appropriate.

For unsigned or internal testing builds, clearly separate the workflow from production distribution.

---

## 17. Final CI/CD and Auto-Update Acceptance Criteria

The migration is not complete until all of the following are demonstrated:

1. Pull requests automatically trigger CI validation.
2. Main branches are protected by successful CI checks.
3. Version tags trigger production release builds.
4. macOS, Windows and Linux packages are built successfully.
5. GitHub Releases are created automatically.
6. Release notes are generated.
7. Update artifacts are signed automatically.
8. Update metadata is generated and published.
9. The updater can retrieve the published release.
10. An installed older version detects a newer version.
11. The newer version downloads and installs successfully.
12. The application restarts successfully after updating.
13. Existing application data remains intact.
14. Invalid update signatures are rejected.
15. Production signing credentials are protected.
16. All workflows are documented and reproducible.

**Definition of done:** A developer should be able to merge changes, create a version tag and let GitHub Actions build, sign and publish the application. Existing users should then receive the new version through the application's built-in automatic update mechanism without manually downloading an installer.

## Final Deliverables

Produce:

1. Fully migrated Tauri 2.x application.
2. Updated project architecture.
3. Electron-to-Tauri API mapping.
4. Rust backend implementation.
5. Updated frontend integration.
6. Updated automated tests.
7. Cross-platform build configurations.
8. Production installers.
9. Updated developer documentation.
10. Migration report containing completed features, outstanding issues and performance comparisons.
11. Clean up electron specific code and dependencies.
12. Verify that the application functions correctly without Electron.
13. Ensure that all platform-specific features work as expected.
14. Validate the automatic update mechanism across all supported platforms.
15. Conduct a final review to ensure all migration goals are met.

**Final objective:** Deliver a production-ready Tauri desktop application that retains the existing 12rew functionality and visual experience while taking advantage of Rust, native operating system integration, improved security and a significantly lighter desktop runtime.