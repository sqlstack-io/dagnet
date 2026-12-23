# Changelog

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
