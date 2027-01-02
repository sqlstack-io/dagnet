# Changelog

## [0.51.2](https://github.com/sqlstack-io/dagnet/compare/v0.51.1...v0.51.2) (2027-01-02)


### Bug Fixes

* protect outputs when pruning old snapshot copies ([#252](https://github.com/sqlstack-io/dagnet/issues/252)) ([d5d66fb](https://github.com/sqlstack-io/dagnet/commit/d5d66fb47eba3784b2b681b3239797d99ed84dc7))

## [0.51.1](https://github.com/sqlstack-io/dagnet/compare/v0.51.0...v0.51.1) (2027-01-02)


### Bug Fixes

* close local worker reply pipes before reaping on shutdown ([#247](https://github.com/sqlstack-io/dagnet/issues/247)) ([27e3908](https://github.com/sqlstack-io/dagnet/commit/27e3908c9e68e2e4ddb5e088465a1ee5b1071240))
* **ui:** let Plan use the full page width ([#236](https://github.com/sqlstack-io/dagnet/issues/236)) ([e63a7f5](https://github.com/sqlstack-io/dagnet/commit/e63a7f5d971a0c71ceb619eec0431044843e9867))

## [0.51.0](https://github.com/sqlstack-io/dagnet/compare/v0.50.0...v0.51.0) (2027-01-02)


### Features

* share live check results across tabs and measure store reads ([#244](https://github.com/sqlstack-io/dagnet/issues/244)) ([809510d](https://github.com/sqlstack-io/dagnet/commit/809510da75a20042bfa66735ca2b9bd1c7669efa))


### Bug Fixes

* limit queue holder reads to active runs ([#246](https://github.com/sqlstack-io/dagnet/issues/246)) ([fa9f7c0](https://github.com/sqlstack-io/dagnet/commit/fa9f7c035d3789c93c09e0b726490e213dabc278))

## [0.50.0](https://github.com/sqlstack-io/dagnet/compare/v0.49.0...v0.50.0) (2027-01-02)


### Features

* **ui:** let hosts add a section after Overview folders ([#241](https://github.com/sqlstack-io/dagnet/issues/241)) ([3158ea0](https://github.com/sqlstack-io/dagnet/commit/3158ea0ffbf9844f4b2fc82594ceedacbfc6b393))
* **ui:** support check labels and linked panels and fit measured results ([#243](https://github.com/sqlstack-io/dagnet/issues/243)) ([89e486a](https://github.com/sqlstack-io/dagnet/commit/89e486ae5989a49d5ae6acf7e7e13f2748d5e9ef))


### Bug Fixes

* **ui:** keep Status rows compact and timestamps readable ([#240](https://github.com/sqlstack-io/dagnet/issues/240)) ([893e377](https://github.com/sqlstack-io/dagnet/commit/893e377de0ef1164e0021e191ecb033fda3435a8))
* **ui:** reduce shared rendering work and enforce browser budgets ([#239](https://github.com/sqlstack-io/dagnet/issues/239)) ([cfc8e9f](https://github.com/sqlstack-io/dagnet/commit/cfc8e9fee559cd8d84d622f711e0d3eebcfe9390))

## [0.49.0](https://github.com/sqlstack-io/dagnet/compare/v0.48.0...v0.49.0) (2027-01-02)


### Features

* **ui:** distinguish read-only lineage and host-defined statuses ([#234](https://github.com/sqlstack-io/dagnet/issues/234)) ([0b077c5](https://github.com/sqlstack-io/dagnet/commit/0b077c5c8fe042a1e306191916cdf050a028e806))
* **ui:** let checks open host links or an evidence panel ([#233](https://github.com/sqlstack-io/dagnet/issues/233)) ([945bd7c](https://github.com/sqlstack-io/dagnet/commit/945bd7c1f4bf21aa37c1b262a1599a54f7897c84))
* **ui:** support host catalog statuses and selection commands ([#232](https://github.com/sqlstack-io/dagnet/issues/232)) ([bf5af6c](https://github.com/sqlstack-io/dagnet/commit/bf5af6c5c7dbe31c5c3d2863c2b1e70975470038))


### Bug Fixes

* **auth:** enforce tag grants on each named snapshot generation ([#231](https://github.com/sqlstack-io/dagnet/issues/231)) ([4473401](https://github.com/sqlstack-io/dagnet/commit/44734017bb480799541da3ee517ce98d481dd975))

## [0.48.0](https://github.com/sqlstack-io/dagnet/compare/v0.47.1...v0.48.0) (2027-01-02)


### Features

* **ui:** share clone and janitor plan views ([#229](https://github.com/sqlstack-io/dagnet/issues/229)) ([7dc2240](https://github.com/sqlstack-io/dagnet/commit/7dc224060f0e62a9c25a110a5ee646717e10cdb6))

## [0.47.1](https://github.com/sqlstack-io/dagnet/compare/v0.47.0...v0.47.1) (2027-01-01)


### Bug Fixes

* **ui:** wrap long names and align the shared Plan filter ([#227](https://github.com/sqlstack-io/dagnet/issues/227)) ([0edca37](https://github.com/sqlstack-io/dagnet/commit/0edca371a2a93a6fc2c21bedf8022031333c34d6))

## [0.47.0](https://github.com/sqlstack-io/dagnet/compare/v0.46.0...v0.47.0) (2027-01-01)


### ⚠ BREAKING CHANGES

* make asset result reuse explicit and verify upstream reads ([#224](https://github.com/sqlstack-io/dagnet/issues/224))

### Features

* make asset result reuse explicit and verify upstream reads ([#224](https://github.com/sqlstack-io/dagnet/issues/224)) ([65df17b](https://github.com/sqlstack-io/dagnet/commit/65df17b82d956d810bd2f1e3b0fc7db6de743e4c))
* **ui:** an app names its own nodes and planning message on the Plan page ([#225](https://github.com/sqlstack-io/dagnet/issues/225)) ([38dc08e](https://github.com/sqlstack-io/dagnet/commit/38dc08e5a410c961ef5a9c6a596b202e256de694))

## [0.46.0](https://github.com/sqlstack-io/dagnet/compare/v0.45.5...v0.46.0) (2027-01-01)


### ⚠ BREAKING CHANGES

* scope asset resource overrides and rename job container limits ([#222](https://github.com/sqlstack-io/dagnet/issues/222))

### Features

* scope asset resource overrides and rename job container limits ([#222](https://github.com/sqlstack-io/dagnet/issues/222)) ([6d5eaa4](https://github.com/sqlstack-io/dagnet/commit/6d5eaa44d25fb7bd350c58609abc0c44e7aabdfc))

## [0.45.5](https://github.com/sqlstack-io/dagnet/compare/v0.45.4...v0.45.5) (2027-01-01)


### Bug Fixes

* skip repeated group reads for a superseded child update ([#220](https://github.com/sqlstack-io/dagnet/issues/220)) ([e1c629e](https://github.com/sqlstack-io/dagnet/commit/e1c629edb60b49761f4fd7095bee022290e0df7b))

## [0.45.4](https://github.com/sqlstack-io/dagnet/compare/v0.45.3...v0.45.4) (2027-01-01)


### Bug Fixes

* **store:** roll back cancelled PostgreSQL transaction starts ([#218](https://github.com/sqlstack-io/dagnet/issues/218)) ([788679b](https://github.com/sqlstack-io/dagnet/commit/788679b970b80ad0c13db7e922d7a43488949388))

## [0.45.3](https://github.com/sqlstack-io/dagnet/compare/v0.45.2...v0.45.3) (2027-01-01)


### Bug Fixes

* **ui:** retain live updates while expanding run groups ([#217](https://github.com/sqlstack-io/dagnet/issues/217)) ([d5a2dc7](https://github.com/sqlstack-io/dagnet/commit/d5a2dc74c05321776f1dd809a202873772387ca4))


### Performance Improvements

* **ui:** share live updates for filtered runs and expanded groups ([#215](https://github.com/sqlstack-io/dagnet/issues/215)) ([ef4260b](https://github.com/sqlstack-io/dagnet/commit/ef4260b15c07496def2d48bf4c5be47772148623))

## [0.45.2](https://github.com/sqlstack-io/dagnet/compare/v0.45.1...v0.45.2) (2026-12-31)


### Performance Improvements

* **ui:** stream changed run and check rows to visible lists ([#213](https://github.com/sqlstack-io/dagnet/issues/213)) ([584660b](https://github.com/sqlstack-io/dagnet/commit/584660b23cc1fa96d777e3fbc2cda9b1e661d3fb))

## [0.45.1](https://github.com/sqlstack-io/dagnet/compare/v0.45.0...v0.45.1) (2026-12-31)


### Performance Improvements

* **ui:** pause background reads in hidden tabs ([#211](https://github.com/sqlstack-io/dagnet/issues/211)) ([08844a1](https://github.com/sqlstack-io/dagnet/commit/08844a12dc2496571ea5496668812614cbd00792))

## [0.45.0](https://github.com/sqlstack-io/dagnet/compare/v0.44.0...v0.45.0) (2026-12-31)


### Features

* **planner:** share expected and written graph fingerprints ([#209](https://github.com/sqlstack-io/dagnet/issues/209)) ([cf47d8d](https://github.com/sqlstack-io/dagnet/commit/cf47d8da66f7e8b1519dde502fe0b848ec1d4d2d))

## [0.44.0](https://github.com/sqlstack-io/dagnet/compare/v0.43.0...v0.44.0) (2026-12-31)


### Features

* **selector:** let a product read selections with its own kinds ([#206](https://github.com/sqlstack-io/dagnet/issues/206)) ([e729f9d](https://github.com/sqlstack-io/dagnet/commit/e729f9d17dfa996c208805ac6f266a1a7a04191e))

## [0.43.0](https://github.com/sqlstack-io/dagnet/compare/v0.42.2...v0.43.0) (2026-12-31)


### ⚠ BREAKING CHANGES

* rename job concurrency limits and require locked DagNet projects ([#204](https://github.com/sqlstack-io/dagnet/issues/204))

### Features

* rename job concurrency limits and require locked DagNet projects ([#204](https://github.com/sqlstack-io/dagnet/issues/204)) ([431e0da](https://github.com/sqlstack-io/dagnet/commit/431e0da17a6e5f88c3372b1f93e62cf0ad4db42c))

## [0.42.2](https://github.com/sqlstack-io/dagnet/compare/v0.42.1...v0.42.2) (2026-12-31)


### Bug Fixes

* respect the local target when reading runs and logs ([#202](https://github.com/sqlstack-io/dagnet/issues/202)) ([421cfc0](https://github.com/sqlstack-io/dagnet/commit/421cfc0668e5a36c3851208f74c4a1a26f10a6fe))

## [0.42.1](https://github.com/sqlstack-io/dagnet/compare/v0.42.0...v0.42.1) (2026-12-31)


### Bug Fixes

* reclaim settled worker containers and report launch failures ([#200](https://github.com/sqlstack-io/dagnet/issues/200)) ([ced8ebe](https://github.com/sqlstack-io/dagnet/commit/ced8ebefe70585c4ee7887ccf2749f77e2b5e454))

## [0.42.0](https://github.com/sqlstack-io/dagnet/compare/v0.41.3...v0.42.0) (2026-12-31)


### ⚠ BREAKING CHANGES

* validate shared project and job settings before execution ([#196](https://github.com/sqlstack-io/dagnet/issues/196))

### Features

* validate shared project and job settings before execution ([#196](https://github.com/sqlstack-io/dagnet/issues/196)) ([af348e7](https://github.com/sqlstack-io/dagnet/commit/af348e7056a16ffe12738b59bc17ec5aa59cf1da))

## [0.41.3](https://github.com/sqlstack-io/dagnet/compare/v0.41.2...v0.41.3) (2026-12-31)


### Performance Improvements

* compare module path components without walking parents ([#197](https://github.com/sqlstack-io/dagnet/issues/197)) ([70d29e9](https://github.com/sqlstack-io/dagnet/commit/70d29e9f79c9a572377997c7a4e57e49db9d5160))

## [0.41.2](https://github.com/sqlstack-io/dagnet/compare/v0.41.1...v0.41.2) (2026-12-30)


### Bug Fixes

* keep sibling jobs visible when opening nested folders ([#194](https://github.com/sqlstack-io/dagnet/issues/194)) ([7ae186c](https://github.com/sqlstack-io/dagnet/commit/7ae186c8474c609d1a995a0d725f74a43791c3a1))

## [0.41.1](https://github.com/sqlstack-io/dagnet/compare/v0.41.0...v0.41.1) (2026-12-30)


### Bug Fixes

* keep nested folders clear of parent headers and check installed hosts ([#191](https://github.com/sqlstack-io/dagnet/issues/191)) ([62d0ec6](https://github.com/sqlstack-io/dagnet/commit/62d0ec633b8184c2574b9f1ff0abb00666733d0b))

## [0.41.0](https://github.com/sqlstack-io/dagnet/compare/v0.40.5...v0.41.0) (2026-12-30)


### Features

* dispatch published jobs to remote sandbox workers ([#189](https://github.com/sqlstack-io/dagnet/issues/189)) ([06642f3](https://github.com/sqlstack-io/dagnet/commit/06642f3efde5b013cf16f600dc4ca76587b2b143))

## [0.40.5](https://github.com/sqlstack-io/dagnet/compare/v0.40.4...v0.40.5) (2026-12-30)


### Performance Improvements

* reuse shared module dependencies within an identity pass ([#187](https://github.com/sqlstack-io/dagnet/issues/187)) ([d8b63f9](https://github.com/sqlstack-io/dagnet/commit/d8b63f92e57836e4cff31676b9e8e327a4523850))

## [0.40.4](https://github.com/sqlstack-io/dagnet/compare/v0.40.3...v0.40.4) (2026-12-30)


### Bug Fixes

* keep older publication rows open across unchanged refreshes ([#185](https://github.com/sqlstack-io/dagnet/issues/185)) ([0d15a42](https://github.com/sqlstack-io/dagnet/commit/0d15a424379bdf783206dfce773f86ce41f4e8fc))

## [0.40.3](https://github.com/sqlstack-io/dagnet/compare/v0.40.2...v0.40.3) (2026-12-30)


### Performance Improvements

* load only the requested run page with its tab counts ([#183](https://github.com/sqlstack-io/dagnet/issues/183)) ([0c34a17](https://github.com/sqlstack-io/dagnet/commit/0c34a17a7b4ce057cde0f45a0610b157cf4a8a43))

## [0.40.2](https://github.com/sqlstack-io/dagnet/compare/v0.40.1...v0.40.2) (2026-12-30)


### Bug Fixes

* renew calendars on hosts without uploaded checkouts ([#181](https://github.com/sqlstack-io/dagnet/issues/181)) ([dd1572b](https://github.com/sqlstack-io/dagnet/commit/dd1572bf2d6f03f5b7a8444a77b28943c71b06e4))

## [0.40.1](https://github.com/sqlstack-io/dagnet/compare/v0.40.0...v0.40.1) (2026-12-30)


### Bug Fixes

* show failed node output and refresh named publications ([#178](https://github.com/sqlstack-io/dagnet/issues/178)) ([305d139](https://github.com/sqlstack-io/dagnet/commit/305d1394c3ce2fcce3b9b1cd3372bbfd9e368666))

## [0.40.0](https://github.com/sqlstack-io/dagnet/compare/v0.39.0...v0.40.0) (2026-12-30)


### Features

* name sandbox workers, slots and per-run processes consistently ([#176](https://github.com/sqlstack-io/dagnet/issues/176)) ([8051931](https://github.com/sqlstack-io/dagnet/commit/8051931a485455e4a963ba18b5f1fdc8482fa93c))

## [0.39.0](https://github.com/sqlstack-io/dagnet/compare/v0.38.1...v0.39.0) (2026-12-30)


### Features

* share NVIDIA GPUs through operator-managed MPS ([#172](https://github.com/sqlstack-io/dagnet/issues/172)) ([c4c9559](https://github.com/sqlstack-io/dagnet/commit/c4c95593f5c06b746c9f5f2d6b313829ab4ebcbd))

## [0.38.1](https://github.com/sqlstack-io/dagnet/compare/v0.38.0...v0.38.1) (2026-12-30)


### Bug Fixes

* keep job folders clear of the run graph toolbar ([#173](https://github.com/sqlstack-io/dagnet/issues/173)) ([1083a22](https://github.com/sqlstack-io/dagnet/commit/1083a226dc4f826236f5aeb85258474e9c1cb138))

## [0.38.0](https://github.com/sqlstack-io/dagnet/compare/v0.37.0...v0.38.0) (2026-12-29)


### Features

* bind exclusive GPUs and custom devices before asset imports ([#169](https://github.com/sqlstack-io/dagnet/issues/169)) ([58f7853](https://github.com/sqlstack-io/dagnet/commit/58f7853aa6fa83a9b58aed0d3cd944f741691eb7))


### Bug Fixes

* stack event text below timestamps and links in narrow run logs ([#170](https://github.com/sqlstack-io/dagnet/issues/170)) ([3530528](https://github.com/sqlstack-io/dagnet/commit/353052875edcd5adf783b1efb72e7f433e445f9a))

## [0.37.0](https://github.com/sqlstack-io/dagnet/compare/v0.36.0...v0.37.0) (2026-12-29)


### Features

* enforce CPU and memory grants for local assets ([#168](https://github.com/sqlstack-io/dagnet/issues/168)) ([21fb886](https://github.com/sqlstack-io/dagnet/commit/21fb8868ad5e1bf7c3665568f079e74bcaebbfd3))
* reserve worker capacity for individual nodes ([#166](https://github.com/sqlstack-io/dagnet/issues/166)) ([48b2a8f](https://github.com/sqlstack-io/dagnet/commit/48b2a8f342420de715814e8a055b31160bdb31b5))

## [0.36.0](https://github.com/sqlstack-io/dagnet/compare/v0.35.0...v0.36.0) (2026-12-29)


### Features

* check changed UI styles against shared tokens ([#162](https://github.com/sqlstack-io/dagnet/issues/162)) ([6baef1a](https://github.com/sqlstack-io/dagnet/commit/6baef1abeb5625180af9606947799bf377393654))
* report worker capacity and check placement in Plan ([#163](https://github.com/sqlstack-io/dagnet/issues/163)) ([d77d8a2](https://github.com/sqlstack-io/dagnet/commit/d77d8a220a5bfa6315da7d9bfb2cc677b499ca2f))

## [0.35.0](https://github.com/sqlstack-io/dagnet/compare/v0.34.1...v0.35.0) (2026-12-29)


### Features

* show selected resource requirements and refuse unsupported builds ([#157](https://github.com/sqlstack-io/dagnet/issues/157)) ([8c8e209](https://github.com/sqlstack-io/dagnet/commit/8c8e2099ab0abd778b88cf275aa0e4e593ab92be))


### Bug Fixes

* keep compact Lineage headings and totals readable ([#159](https://github.com/sqlstack-io/dagnet/issues/159)) ([1d8a4ab](https://github.com/sqlstack-io/dagnet/commit/1d8a4ab092ac1299aee29513d0561f3cca6a9969))

## [0.34.1](https://github.com/sqlstack-io/dagnet/compare/v0.34.0...v0.34.1) (2026-12-29)


### Performance Improvements

* reduce shared Overview render work and group visible runs once ([#158](https://github.com/sqlstack-io/dagnet/issues/158)) ([d59c386](https://github.com/sqlstack-io/dagnet/commit/d59c3864e06e673d6742c34c6f8ed0a787643b30))

## [0.34.0](https://github.com/sqlstack-io/dagnet/compare/v0.33.1...v0.34.0) (2026-12-29)


### Features

* group retained publications by snapshot and page older versions ([#155](https://github.com/sqlstack-io/dagnet/issues/155)) ([889e674](https://github.com/sqlstack-io/dagnet/commit/889e674f6c84c57594b2e369b5315cd59c455f55))

## [0.33.1](https://github.com/sqlstack-io/dagnet/compare/v0.33.0...v0.33.1) (2026-12-29)


### Bug Fixes

* keep status reasons and retry guidance readable on phones ([#153](https://github.com/sqlstack-io/dagnet/issues/153)) ([276562b](https://github.com/sqlstack-io/dagnet/commit/276562b71b353397d16908e66fab356c87004e5b))
* list only publishable checkout changes for approval ([#152](https://github.com/sqlstack-io/dagnet/issues/152)) ([983c82e](https://github.com/sqlstack-io/dagnet/commit/983c82e840e7db6115fe38cbb5b91adda02eb31a))

## [0.33.0](https://github.com/sqlstack-io/dagnet/compare/v0.32.1...v0.33.0) (2026-12-29)


### Features

* show calendar coverage and renewal progress ([#146](https://github.com/sqlstack-io/dagnet/issues/146)) ([555c43b](https://github.com/sqlstack-io/dagnet/commit/555c43b5f014750c8c4356177a2cc9a4b3036bfd))


### Bug Fixes

* keep in-flight catalog reads together during republish ([#151](https://github.com/sqlstack-io/dagnet/issues/151)) ([1bb2cba](https://github.com/sqlstack-io/dagnet/commit/1bb2cba95b0b699187b4f9896bea449f0e7dd003))

## [0.32.1](https://github.com/sqlstack-io/dagnet/compare/v0.32.0...v0.32.1) (2026-12-29)


### Bug Fixes

* keep the enclosing folder header in reach after collapse ([#148](https://github.com/sqlstack-io/dagnet/issues/148)) ([00057ad](https://github.com/sqlstack-io/dagnet/commit/00057add9926ec4ad245574e5442ce18dd8127bd))

## [0.32.0](https://github.com/sqlstack-io/dagnet/compare/v0.31.9...v0.32.0) (2026-12-29)


### Features

* renew serving calendars without publishing another version ([#142](https://github.com/sqlstack-io/dagnet/issues/142)) ([5df915c](https://github.com/sqlstack-io/dagnet/commit/5df915c97e7d9a33b961ad001ef01b71df637e56))

## [0.31.9](https://github.com/sqlstack-io/dagnet/compare/v0.31.8...v0.31.9) (2026-12-29)


### Bug Fixes

* keep folder status words when they fit below the icon ([#143](https://github.com/sqlstack-io/dagnet/issues/143)) ([5401717](https://github.com/sqlstack-io/dagnet/commit/5401717b3f190132818ba3a36b056b6fc0ad4ae8))

## [0.31.8](https://github.com/sqlstack-io/dagnet/compare/v0.31.7...v0.31.8) (2026-12-29)


### Bug Fixes

* keep account actions and failed run guidance visible ([#140](https://github.com/sqlstack-io/dagnet/issues/140)) ([ca1ffdd](https://github.com/sqlstack-io/dagnet/commit/ca1ffddfa599aa5e80cbf1889f1e178df887ca63))

## [0.31.7](https://github.com/sqlstack-io/dagnet/compare/v0.31.6...v0.31.7) (2026-12-29)


### Bug Fixes

* warn when a calendar runs out of scheduled times ([#138](https://github.com/sqlstack-io/dagnet/issues/138)) ([076c8bc](https://github.com/sqlstack-io/dagnet/commit/076c8bc78724b6d32c7f5d75519345b3fbb0f4b5))

## [0.31.6](https://github.com/sqlstack-io/dagnet/compare/v0.31.5...v0.31.6) (2026-12-29)


### Bug Fixes

* keep Lineage card and box text readable through full zoom ([#136](https://github.com/sqlstack-io/dagnet/issues/136)) ([8003752](https://github.com/sqlstack-io/dagnet/commit/80037527c6516d0b6abb91399d521d5442512bea))

## [0.31.5](https://github.com/sqlstack-io/dagnet/compare/v0.31.4...v0.31.5) (2026-12-29)


### Bug Fixes

* rebuild required group inputs on confirmed version changes ([#134](https://github.com/sqlstack-io/dagnet/issues/134)) ([24fe2a4](https://github.com/sqlstack-io/dagnet/commit/24fe2a4c5c4579d55cad38a558d7e4595f5364a3))

## [0.31.4](https://github.com/sqlstack-io/dagnet/compare/v0.31.3...v0.31.4) (2026-12-29)


### Bug Fixes

* keep grouped runs on one checkout and restore Runs after version changes ([#132](https://github.com/sqlstack-io/dagnet/issues/132)) ([71d907a](https://github.com/sqlstack-io/dagnet/commit/71d907a983595d62b9b752dd2569179b1be0a8c8))

## [0.31.3](https://github.com/sqlstack-io/dagnet/compare/v0.31.2...v0.31.3) (2026-12-28)


### Bug Fixes

* keep queued default job groups on default snapshots ([#130](https://github.com/sqlstack-io/dagnet/issues/130)) ([738c571](https://github.com/sqlstack-io/dagnet/commit/738c5713926939e2107780cf7d7c94de9497843b))

## [0.31.2](https://github.com/sqlstack-io/dagnet/compare/v0.31.1...v0.31.2) (2026-12-28)


### Bug Fixes

* show the generation a named run queued on ([#127](https://github.com/sqlstack-io/dagnet/issues/127)) ([9cdbb8c](https://github.com/sqlstack-io/dagnet/commit/9cdbb8cff455dddd92dd6c5b6d567308bb243463))
* trim location-only sidebars and Overview grouping work ([#129](https://github.com/sqlstack-io/dagnet/issues/129)) ([d99de13](https://github.com/sqlstack-io/dagnet/commit/d99de13436fcaaeffa0a717710431ed70294911a))

## [0.31.1](https://github.com/sqlstack-io/dagnet/compare/v0.31.0...v0.31.1) (2026-12-28)


### Bug Fixes

* let graph hosts choose default node fields ([#125](https://github.com/sqlstack-io/dagnet/issues/125)) ([9700da4](https://github.com/sqlstack-io/dagnet/commit/9700da4cd46a9bcfb69589145cbd5a4b65db573e))

## [0.31.0](https://github.com/sqlstack-io/dagnet/compare/v0.30.0...v0.31.0) (2026-12-28)


### Features

* view and run named checkouts and show publication accounts ([#121](https://github.com/sqlstack-io/dagnet/issues/121)) ([480df85](https://github.com/sqlstack-io/dagnet/commit/480df85bde3e0341ddc699e8af55151b35d1188b))


### Bug Fixes

* accept optional failure details in lifecycle events ([#124](https://github.com/sqlstack-io/dagnet/issues/124)) ([bb52021](https://github.com/sqlstack-io/dagnet/commit/bb52021e83d026cee634f4cb6a9597c8268fa3de))

## [0.30.0](https://github.com/sqlstack-io/dagnet/compare/v0.29.2...v0.30.0) (2026-12-28)


### Features

* distinguish build groups, show artifact storage and keep small graphs readable ([#120](https://github.com/sqlstack-io/dagnet/issues/120)) ([c560072](https://github.com/sqlstack-io/dagnet/commit/c56007271f501511305684c31311bd507543e443))

## [0.29.2](https://github.com/sqlstack-io/dagnet/compare/v0.29.1...v0.29.2) (2026-12-28)


### Bug Fixes

* include providers and runtime in result keys; upgrading recomputes every cached asset once ([#118](https://github.com/sqlstack-io/dagnet/issues/118)) ([649032f](https://github.com/sqlstack-io/dagnet/commit/649032f00849fa3b36431588ab7b14e022528fa2))

## [0.29.1](https://github.com/sqlstack-io/dagnet/compare/v0.29.0...v0.29.1) (2026-12-28)


### Bug Fixes

* include uv.lock in asset result keys ([#116](https://github.com/sqlstack-io/dagnet/issues/116)) ([e7a98a2](https://github.com/sqlstack-io/dagnet/commit/e7a98a22a49cfb195ebbac470107be20e87082a3))

## [0.29.0](https://github.com/sqlstack-io/dagnet/compare/v0.28.0...v0.29.0) (2026-12-28)


### Features

* share target publication mode and checkout delivery with hosts ([#114](https://github.com/sqlstack-io/dagnet/issues/114)) ([d2e9180](https://github.com/sqlstack-io/dagnet/commit/d2e91809d1b0d7e40c079563437ecf28e38c273b))

## [0.28.0](https://github.com/sqlstack-io/dagnet/compare/v0.27.1...v0.28.0) (2026-12-28)


### Features

* share rerun source access, cancellation fields and run views ([#112](https://github.com/sqlstack-io/dagnet/issues/112)) ([f911ce7](https://github.com/sqlstack-io/dagnet/commit/f911ce7b3531a7e1f834068c07ff96dfb3e37dc5))

## [0.27.1](https://github.com/sqlstack-io/dagnet/compare/v0.27.0...v0.27.1) (2026-12-28)


### Bug Fixes

* honor plain HTTP consent on signed-in sensor reads ([#110](https://github.com/sqlstack-io/dagnet/issues/110)) ([b82f50f](https://github.com/sqlstack-io/dagnet/commit/b82f50f1df248e918b0337bea1b0aa11236b9bb9))

## [0.27.0](https://github.com/sqlstack-io/dagnet/compare/v0.26.0...v0.27.0) (2026-12-28)


### Features

* share checkout publication with default-only hosts ([#108](https://github.com/sqlstack-io/dagnet/issues/108)) ([98e5413](https://github.com/sqlstack-io/dagnet/commit/98e5413944426e1ef44f8b04e5dfe326959e6d86))

## [0.26.0](https://github.com/sqlstack-io/dagnet/compare/v0.25.2...v0.26.0) (2026-12-27)


### Features

* share run policies, asset results and queue actions across hosts ([#106](https://github.com/sqlstack-io/dagnet/issues/106)) ([9bd1b96](https://github.com/sqlstack-io/dagnet/commit/9bd1b9648dcb78eb2f834d6567791601951488d7))

## [0.25.2](https://github.com/sqlstack-io/dagnet/compare/v0.25.1...v0.25.2) (2026-12-27)


### Bug Fixes

* accept case-insensitive bearer authentication schemes ([#103](https://github.com/sqlstack-io/dagnet/issues/103)) ([5ecc2ee](https://github.com/sqlstack-io/dagnet/commit/5ecc2eeba91e46515ebc485625ee796aa1f52fc6))
* index expired location work including completed requests ([#105](https://github.com/sqlstack-io/dagnet/issues/105)) ([983bb3a](https://github.com/sqlstack-io/dagnet/commit/983bb3a9b865b791da306091fc047f0b6893c650))

## [0.25.1](https://github.com/sqlstack-io/dagnet/compare/v0.25.0...v0.25.1) (2026-12-27)


### Bug Fixes

* bound writer work for event retention ([#101](https://github.com/sqlstack-io/dagnet/issues/101)) ([71dc74f](https://github.com/sqlstack-io/dagnet/commit/71dc74fd4ebabf8b213f0eab75363a45082b85ec))

## [0.25.0](https://github.com/sqlstack-io/dagnet/compare/v0.24.0...v0.25.0) (2026-12-27)


### Features

* serve a target's snapshot documents to people who may list it ([#98](https://github.com/sqlstack-io/dagnet/issues/98)) ([f6c4c8f](https://github.com/sqlstack-io/dagnet/commit/f6c4c8f742753e4c21186c5d2d6c4d8e7b8d95ad))
* share launch handling and the settings permission table ([#99](https://github.com/sqlstack-io/dagnet/issues/99)) ([53ca647](https://github.com/sqlstack-io/dagnet/commit/53ca647e781b1e82d4f364497b610e23c59db477))

## [0.24.0](https://github.com/sqlstack-io/dagnet/compare/v0.23.0...v0.24.0) (2026-12-27)


### Features

* share Python checks, discovery and job graph state ([#95](https://github.com/sqlstack-io/dagnet/issues/95)) ([520039b](https://github.com/sqlstack-io/dagnet/commit/520039b3290c4cb2a34494b51b492f3f68c1850c))

## [0.23.0](https://github.com/sqlstack-io/dagnet/compare/v0.22.0...v0.23.0) (2026-12-27)


### Features

* share run routes and host-independent server operations ([#93](https://github.com/sqlstack-io/dagnet/issues/93)) ([d1581eb](https://github.com/sqlstack-io/dagnet/commit/d1581eb239641e5ea94e8ce33d1d896c8ad7118b))

## [0.22.0](https://github.com/sqlstack-io/dagnet/compare/v0.21.0...v0.22.0) (2026-12-27)


### Features

* serve project reads with host-specific selections, health and snapshots ([#92](https://github.com/sqlstack-io/dagnet/issues/92)) ([2b9fd8c](https://github.com/sqlstack-io/dagnet/commit/2b9fd8cbe647cec2f07fae6e8a71ec866c2dea6b))

## [0.21.0](https://github.com/sqlstack-io/dagnet/compare/v0.20.0...v0.21.0) (2026-12-27)


### Features

* serve person reads and publish sensors for any host ([#89](https://github.com/sqlstack-io/dagnet/issues/89)) ([7165f3b](https://github.com/sqlstack-io/dagnet/commit/7165f3b8185f800177af17b70857e61166a7cdc8))

## [0.20.0](https://github.com/sqlstack-io/dagnet/compare/v0.19.0...v0.20.0) (2026-12-26)


### Features

* run Recall delivery passes, backlogs and lost runs in DagNet ([#87](https://github.com/sqlstack-io/dagnet/issues/87)) ([cc6ae11](https://github.com/sqlstack-io/dagnet/commit/cc6ae116003dad8550b7df2102dcccee79d699a3))

## [0.19.0](https://github.com/sqlstack-io/dagnet/compare/v0.18.1...v0.19.0) (2026-12-26)


### Features

* share custom role rules, sensor results and snapshot document reads with hosts ([#84](https://github.com/sqlstack-io/dagnet/issues/84)) ([f8d0ca8](https://github.com/sqlstack-io/dagnet/commit/f8d0ca888ed37dc215d312e1a27f43085a929b8e))

## [0.18.1](https://github.com/sqlstack-io/dagnet/compare/v0.18.0...v0.18.1) (2026-12-26)


### Bug Fixes

* keep a store's concurrent index builds to its own schema ([#81](https://github.com/sqlstack-io/dagnet/issues/81)) ([a65edbf](https://github.com/sqlstack-io/dagnet/commit/a65edbf05f6b6522bd2d9f8584e607235f7718ce))
* keep the rerun header on one line and say what each rerun choice includes ([#80](https://github.com/sqlstack-io/dagnet/issues/80)) ([b55b503](https://github.com/sqlstack-io/dagnet/commit/b55b50357dc99a28959d1bc805fb03cb9be125dd))
* keep the run page following a run through failed and early reads ([#83](https://github.com/sqlstack-io/dagnet/issues/83)) ([aa05fd3](https://github.com/sqlstack-io/dagnet/commit/aa05fd3f9d76746ce94e6959f4e5156bf5121260))

## [0.18.0](https://github.com/sqlstack-io/dagnet/compare/v0.17.2...v0.18.0) (2026-12-26)


### Miscellaneous Chores

* release 0.18.0 ([#78](https://github.com/sqlstack-io/dagnet/issues/78)) ([a665583](https://github.com/sqlstack-io/dagnet/commit/a665583e9146bcfdcb30e44b0c8cc4ca97d9e188))

## [0.17.2](https://github.com/sqlstack-io/dagnet/compare/v0.17.1...v0.17.2) (2026-12-25)


### Bug Fixes

* **ui:** read the catalog host's filter once per list, not once per node ([#76](https://github.com/sqlstack-io/dagnet/issues/76)) ([9f45a45](https://github.com/sqlstack-io/dagnet/commit/9f45a458550dfbcb59194b78525e17ac543fb342))

## [0.17.1](https://github.com/sqlstack-io/dagnet/compare/v0.17.0...v0.17.1) (2026-12-25)


### Bug Fixes

* **ui:** keep layout code out of the page's scripts ([#73](https://github.com/sqlstack-io/dagnet/issues/73)) ([39e3dce](https://github.com/sqlstack-io/dagnet/commit/39e3dce7a16bc981730e970c300e9c16c6661a09))

## [0.17.0](https://github.com/sqlstack-io/dagnet/compare/v0.16.0...v0.17.0) (2026-12-25)


### Features

* Python asset identity covers the modules it reaches ([#68](https://github.com/sqlstack-io/dagnet/issues/68)) ([8238bda](https://github.com/sqlstack-io/dagnet/commit/8238bdaa67f1d19dba6fc992d00e32f63410b962))
* **ui:** the hooks and shared behaviour SQLBuild's pages need ([#70](https://github.com/sqlstack-io/dagnet/issues/70)) ([660a4bf](https://github.com/sqlstack-io/dagnet/commit/660a4bf9189581bddc8d16a7d3f99a95f876017d))


### Bug Fixes

* exit cleanly when a command output sink outlasts the exit wait ([#72](https://github.com/sqlstack-io/dagnet/issues/72)) ([bfd9719](https://github.com/sqlstack-io/dagnet/commit/bfd9719447893f2b1cc4a0f235ca0e253dc40d7e))

## [0.16.0](https://github.com/sqlstack-io/dagnet/compare/v0.15.0...v0.16.0) (2026-12-25)


### Features

* the app on SQLBuild's navigation and views ([#67](https://github.com/sqlstack-io/dagnet/issues/67)) ([cdac914](https://github.com/sqlstack-io/dagnet/commit/cdac914682d840478c21b6c0214d1f0f78ed84ae))

## [0.15.0](https://github.com/sqlstack-io/dagnet/compare/v0.14.1...v0.15.0) (2026-12-25)


### Features

* overview, nodes, health, selection and settings pages in the app ([#65](https://github.com/sqlstack-io/dagnet/issues/65)) ([2a9cf79](https://github.com/sqlstack-io/dagnet/commit/2a9cf795d303b95ce8105b0448376a8fd6defbc6))

## [0.14.1](https://github.com/sqlstack-io/dagnet/compare/v0.14.0...v0.14.1) (2026-12-25)


### Bug Fixes

* advance PostgreSQL group runs for hosts without definition documents, and carry the run core's own tests ([#55](https://github.com/sqlstack-io/dagnet/issues/55)) ([46206d3](https://github.com/sqlstack-io/dagnet/commit/46206d3cfa39f8281b998297ea5a27d7ddccdeff))
* keep store opens spawnable and build the run-core tests after the exit-code field ([#63](https://github.com/sqlstack-io/dagnet/issues/63)) ([e75effc](https://github.com/sqlstack-io/dagnet/commit/e75effce2af1a1c5c119bb392d3f01f842c6ac35))
* let a PostgreSQL store open while another server builds a concurrent index on a table its open statements index ([#60](https://github.com/sqlstack-io/dagnet/issues/60)) ([b2d77e5](https://github.com/sqlstack-io/dagnet/commit/b2d77e5ca00637053865488cc83e8be646ed87d6))
* stamp each run change after its run's newest event ([#61](https://github.com/sqlstack-io/dagnet/issues/61)) ([5a533f5](https://github.com/sqlstack-io/dagnet/commit/5a533f5bc85e99d774dc1a6e2a86df06fed0bfa7))

## [0.14.0](https://github.com/sqlstack-io/dagnet/compare/v0.13.1...v0.14.0) (2026-12-24)


### Features

* run job groups, reruns and cancels in dgn server ([#56](https://github.com/sqlstack-io/dagnet/issues/56)) ([4b58258](https://github.com/sqlstack-io/dagnet/commit/4b58258bb2881da6ffda671e56bd78c137bddfa5))

## [0.13.1](https://github.com/sqlstack-io/dagnet/compare/v0.13.0...v0.13.1) (2026-12-24)


### Bug Fixes

* let a PostgreSQL store open while another server builds a concurrent index ([#57](https://github.com/sqlstack-io/dagnet/issues/57)) ([f5b7aee](https://github.com/sqlstack-io/dagnet/commit/f5b7aee5b578123b65a1a132569eb4555c58c0c9))

## [0.13.0](https://github.com/sqlstack-io/dagnet/compare/v0.12.0...v0.13.0) (2026-12-24)


### Features

* page the Recall delivery listing over rolling windows of finished runs ([#53](https://github.com/sqlstack-io/dagnet/issues/53)) ([9a1f4d5](https://github.com/sqlstack-io/dagnet/commit/9a1f4d59b8e802561cb12cc82f70ffdd61e4fc97))

## [0.12.0](https://github.com/sqlstack-io/dagnet/compare/v0.11.0...v0.12.0) (2026-12-24)


### Features

* serve maintenance, checks, selection, problems and health in dgn server ([#50](https://github.com/sqlstack-io/dagnet/issues/50)) ([f2b1ec9](https://github.com/sqlstack-io/dagnet/commit/f2b1ec95320d4ad9d1892bd8ff635ea976723f33))


### Bug Fixes

* show a person only the discovered nodes they may view ([#52](https://github.com/sqlstack-io/dagnet/issues/52)) ([7ca3257](https://github.com/sqlstack-io/dagnet/commit/7ca325723f6abedbe9eacf3ca4101e085b831e05))

## [0.11.0](https://github.com/sqlstack-io/dagnet/compare/v0.10.0...v0.11.0) (2026-12-24)


### Features

* run named snapshots and read jobs, triggers and sensors on dgn server ([#48](https://github.com/sqlstack-io/dagnet/issues/48)) ([4a305a7](https://github.com/sqlstack-io/dagnet/commit/4a305a7716e460d782bcad7ffebd4b73ff5e70ae))

## [0.10.0](https://github.com/sqlstack-io/dagnet/compare/v0.9.1...v0.10.0) (2026-12-23)


### Features

* build a component's concurrent indexes without blocking writes ([#46](https://github.com/sqlstack-io/dagnet/issues/46)) ([1c8560e](https://github.com/sqlstack-io/dagnet/commit/1c8560e56e347689651e972c199297864cdeb8a2))
* serve a web UI from dgn server, with Status and sign-in ([#44](https://github.com/sqlstack-io/dagnet/issues/44)) ([0027f3c](https://github.com/sqlstack-io/dagnet/commit/0027f3c16204cd7b3b28e8ffb468dace1cb65053))
* serve signed-in run reads and the Runs pages from dgn server ([#45](https://github.com/sqlstack-io/dagnet/issues/45)) ([141914a](https://github.com/sqlstack-io/dagnet/commit/141914ae35314647b99993d4f100b5457bb2d395))


### Bug Fixes

* **ci:** let the clutter guard accept declared error codes and run-log code ([#39](https://github.com/sqlstack-io/dagnet/issues/39)) ([57c3c34](https://github.com/sqlstack-io/dagnet/commit/57c3c345caaf924ee9ecce1412f823c12eea2aff))
* let a store open succeed when a concurrent index build fails ([#47](https://github.com/sqlstack-io/dagnet/issues/47)) ([7e0ce4f](https://github.com/sqlstack-io/dagnet/commit/7e0ce4fe0c80b7754c6f55ebf2bc7951be39279c))
* look up each run's claim by its ID when listing runs' invocations ([#41](https://github.com/sqlstack-io/dagnet/issues/41)) ([cb1a013](https://github.com/sqlstack-io/dagnet/commit/cb1a01350af603ea6b27189da78eef354797a140))

## [0.9.1](https://github.com/sqlstack-io/dagnet/compare/v0.9.0...v0.9.1) (2026-12-23)


### Bug Fixes

* take the lifecycle producer and output product name from the host ([#37](https://github.com/sqlstack-io/dagnet/issues/37)) ([f4c373b](https://github.com/sqlstack-io/dagnet/commit/f4c373b4b05daac8ecee1f2bc036d538474b962e))

## [0.9.0](https://github.com/sqlstack-io/dagnet/compare/v0.8.0...v0.9.0) (2026-12-23)


### Features

* let host extensions register DagNet's shared Python bindings ([#35](https://github.com/sqlstack-io/dagnet/issues/35)) ([6394a0e](https://github.com/sqlstack-io/dagnet/commit/6394a0e0dd38f8c5ef5096ed3ac00c60cac65f3c))

## [0.8.0](https://github.com/sqlstack-io/dagnet/compare/v0.7.0...v0.8.0) (2026-12-22)


### Features

* run a standalone scheduled project from the installed wheel ([#34](https://github.com/sqlstack-io/dagnet/issues/34)) ([c5ca9b1](https://github.com/sqlstack-io/dagnet/commit/c5ca9b1e8b7b6eca2d60835e05372bc581fa1754))
* sign in through trusted proxies and confirm default publications ([#32](https://github.com/sqlstack-io/dagnet/issues/32)) ([29bc7b9](https://github.com/sqlstack-io/dagnet/commit/29bc7b9024b83bbf15091a9dc7721295cbfb1f57))

## [0.7.0](https://github.com/sqlstack-io/dagnet/compare/v0.6.0...v0.7.0) (2026-12-22)


### Features

* share command handling and run DagNet projects from the installed CLI ([#30](https://github.com/sqlstack-io/dagnet/issues/30)) ([ab0a55c](https://github.com/sqlstack-io/dagnet/commit/ab0a55c02855130bee95e562ad3f55ec542a9577))

## [0.6.0](https://github.com/sqlstack-io/dagnet/compare/v0.5.0...v0.6.0) (2026-12-22)


### Features

* share the control plane and server contracts ([#28](https://github.com/sqlstack-io/dagnet/issues/28)) ([d895c1d](https://github.com/sqlstack-io/dagnet/commit/d895c1df7ef7f47eeb2190d6260fd577c75ef550))

## [0.5.0](https://github.com/sqlstack-io/dagnet/compare/v0.4.1...v0.5.0) (2026-12-22)


### Features

* share Python runtime sessions and fixture execution across hosts ([#26](https://github.com/sqlstack-io/dagnet/issues/26)) ([5528ddd](https://github.com/sqlstack-io/dagnet/commit/5528ddd8b90d2a1c84ca8112aadc6e3d837afb15))

## [0.4.1](https://github.com/sqlstack-io/dagnet/compare/v0.4.0...v0.4.1) (2026-12-21)


### Bug Fixes

* resolve snapshot dependencies alongside dbt-core ([#24](https://github.com/sqlstack-io/dagnet/issues/24)) ([a44c2d1](https://github.com/sqlstack-io/dagnet/commit/a44c2d1c23fe1aba97db8efc35f02a24ce78c9c2))

## [0.4.0](https://github.com/sqlstack-io/dagnet/compare/v0.3.0...v0.4.0) (2026-12-21)


### Features

* ship the core control schema and component migrations ([#22](https://github.com/sqlstack-io/dagnet/issues/22)) ([a514da6](https://github.com/sqlstack-io/dagnet/commit/a514da68f5cb57a43e34f0b2a0bfb863e465459b))

## [0.3.0](https://github.com/sqlstack-io/dagnet/compare/v0.2.1...v0.3.0) (2026-12-21)


### Features

* prepare deterministic checkout bundles and submit snapshot requests ([#19](https://github.com/sqlstack-io/dagnet/issues/19)) ([514621f](https://github.com/sqlstack-io/dagnet/commit/514621f7b40761f1bc49d68d9e6699e16e728d82))

## [0.2.1](https://github.com/sqlstack-io/dagnet/compare/v0.2.0...v0.2.1) (2026-12-21)


### Bug Fixes

* load asset exports only when requested ([#16](https://github.com/sqlstack-io/dagnet/issues/16)) ([bfc4987](https://github.com/sqlstack-io/dagnet/commit/bfc4987c689a78677109a612bf2cc2831ddea41d))

## [0.2.0](https://github.com/sqlstack-io/dagnet/compare/v0.1.3...v0.2.0) (2026-12-21)


### Features

* store versioned asset outputs and reuse matching results before dispatch ([#14](https://github.com/sqlstack-io/dagnet/issues/14)) ([c232c68](https://github.com/sqlstack-io/dagnet/commit/c232c68f1589e45a179ea38d5b93bd2b138b6ae2))

## [0.1.3](https://github.com/sqlstack-io/dagnet/compare/v0.1.2...v0.1.3) (2026-12-21)


### Bug Fixes

* report invalid audit metadata and test the standalone runtime against SQLBuild ([#11](https://github.com/sqlstack-io/dagnet/issues/11)) ([d753ed8](https://github.com/sqlstack-io/dagnet/commit/d753ed8dc98daf062937e962aeae823b832f5ad5))

## [0.1.2](https://github.com/sqlstack-io/dagnet/compare/v0.1.1...v0.1.2) (2026-12-21)


### Bug Fixes

* install DagNet directly in site-packages ([#8](https://github.com/sqlstack-io/dagnet/issues/8)) ([cbf5223](https://github.com/sqlstack-io/dagnet/commit/cbf5223712622bfb717e2ba748a977b0714c66f5))

## [0.1.1](https://github.com/sqlstack-io/dagnet/compare/v0.1.0...v0.1.1) (2026-12-21)


### Bug Fixes

* preserve Dagnet imports during host upgrades ([#6](https://github.com/sqlstack-io/dagnet/issues/6)) ([f7a7755](https://github.com/sqlstack-io/dagnet/commit/f7a7755d36c68a02fa288aba36b2e84b3df9e3a2))

## [0.1.0](https://github.com/sqlstack-io/dagnet/compare/v0.0.2...v0.1.0) (2026-12-20)


### Features

* ship the standalone Python runtime ([#4](https://github.com/sqlstack-io/dagnet/issues/4)) ([fc9d7b1](https://github.com/sqlstack-io/dagnet/commit/fc9d7b167f6a29eeabe714174342248ecf89f92c))

## [0.0.2](https://github.com/sqlstack-io/dagnet/compare/v0.0.1...v0.0.2) (2026-12-20)


### Bug Fixes

* package provider settings and output defaults for standalone installs ([#2](https://github.com/sqlstack-io/dagnet/issues/2)) ([49085c1](https://github.com/sqlstack-io/dagnet/commit/49085c147d47879b0ab517d0aeca7f8e8f22dbb2))
