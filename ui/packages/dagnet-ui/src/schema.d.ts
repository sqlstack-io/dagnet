// Generated from fixture-host --openapi. Run npm run generate; do not edit.
export interface paths {
    "/api/admin/artifact-stores": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Each target's artifact store; only administrators read where the server keeps its files, as with the server's settings. */
        get: operations["readArtifactStores"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/locations/{location_id}/targets/{target}/roles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listRoleDefinitions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/people": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPeople"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/people/{principal_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["changeAdministrator"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/roles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listRoleHoldings"];
        put?: never;
        post: operations["assignBuiltinRole"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/server": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readServerSettings"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/service-accounts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Every service account by name with its working keys, never the keys themselves. Needs user.manage or role.assign. */
        get: operations["listServiceAccounts"];
        put?: never;
        /** @description Adds a service account with a built-in role everywhere and returns its first key, only this once. Needs user.manage and role.assign. */
        post: operations["createServiceAccount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/service-accounts/{principal_id}/disabled": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** @description Disabling refuses every key of the account at once; enabling accepts the same keys again. Needs user.manage. */
        post: operations["setServiceAccountDisabled"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/service-accounts/{principal_id}/keys": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** @description Issues a new key, returned only this once. The replaced key works on for overlap_minutes (at most 1440), else stops now; a key already in an overlap stops now. Needs user.manage. */
        post: operations["rotateServiceAccountKey"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/service-accounts/{principal_id}/keys/{key_id}/revoke": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** @description Stops one working key now, such as an old key before its overlap ends. Needs user.manage. */
        post: operations["revokeServiceAccountKey"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/admin/service-accounts/{principal_id}/role": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** @description Gives the account a built-in role everywhere in place of its other built-in roles everywhere. Needs role.assign. */
        post: operations["setServiceAccountRole"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/cli/approve": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["approveCliLogin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/cli/claim": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["claimCliLogin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/cli/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["startCliLogin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/login-mode": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Answered only by a server without sign-in for people, so a browser or dgn login can say so instead of offering a password. */
        get: operations["readLoginMode"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/logout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["logoutSession"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/oidc/callback": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Validates one browser-bound code and issues a bounded browser session for an explicitly bound person; no provisioning, personal API tokens or implicit grants. */
        get: operations["oidcIdentity"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/oidc/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Begins a browser-bound code flow with S256 PKCE; no account provisioning or grants. */
        get: operations["loginOidc"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/password": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["changePassword"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/password/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["loginPassword"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/password/people": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["createPasswordPerson"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/auth/session": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["currentSession"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/audit": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readSecurityAudit"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/bootstrap": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readBootstrap"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/acknowledgements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listRunAcknowledgements"];
        put?: never;
        post: operations["acknowledgeRun"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/attention-acknowledgements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listAttentionAcknowledgements"];
        put?: never;
        post: operations["acknowledgeAttention"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/changes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["subscribeChanges"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/checks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonChecks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonCheckHistory"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}/results/{event_id}/evidence": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonCheckEvidence"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/discovered": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readDiscovered"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/health": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonLocationHealth"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/jobs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonJobs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/jobs/{job_key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonJob"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/lost-run-blocks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonLostRunBlocks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/node-errors": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["readPersonRunNodeErrors"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/node-states": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonNodeStates"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/nodes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonCatalogNodes"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/code": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonNodeCode"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/runs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonNodeRuns"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/providers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonProviders"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/publication-groups": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPublicationGroups"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/publication-history": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonPublications"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/republish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["requestRepublish"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/republish/{request_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readRepublish"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRuns"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/page": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRunPage"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/checks/{result_id}/evidence": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonRunCheckEvidence"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/edges": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRunEdges"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRunEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/family": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonRunFamily"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/follow": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["followPersonRun"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/lost-run-blocks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonLostRunBlocks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/node-changes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRunNodeChanges"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRunNodes"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes/{node_key}/error": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonRunNodeError"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonRunOutput"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output/download": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["downloadPersonRunOutput"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output/index": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonRunOutputIndex"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output/lines": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonRunOutputLines"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output/matches": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["countPersonRunOutputMatches"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output/search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["searchPersonRunOutput"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/root-failures": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonRunRootFailures"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/selection": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["evaluateSelection"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/selection/runs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPastRuns"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/selection/variables": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readSelectionVariables"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/selection/vocabulary": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readSelectionVocabulary"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/sensors/{name}/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonSensorEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/skipped-event-dismissals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["dismissSkippedEvent"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/snapshot-documents/{kind}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonSnapshotDocument"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/snapshot-names": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listSnapshotNames"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readNamedProject"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}/nodes/{node_key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readNamedNode"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}/selection": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["evaluateNamedSelection"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/snapshots": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonSnapshots"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/ticks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonTargetTicks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/triggers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonTriggers"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/triggers/{trigger_id}/changes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonTriggerChanges"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/triggers/{trigger_id}/sensor": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonSensorState"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/locations/{location_id}/targets/{target}/triggers/{trigger_id}/ticks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonTicks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/platform/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPersonPlatformEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/platform/problems": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readPersonPlatformProblems"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/preferences/{key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["setPreference"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Queues a run of a published job for a person who may run it, narrowed by the selectors they gave, or names the waiting run it joins. */
        post: operations["requestJobRun"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancelPersonRun"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/cancel-member": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancelGroupMember"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/plan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** What a run request would build now, without queuing it. */
        post: operations["planJobRun"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/rerun": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["rerunPersonRun"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/retry-member": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["retryGroupMember"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/retry-member/confirm": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["confirmAssetRetry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/retry-member/plan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["planAssetRetry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/runs/{run_id}/confirm-stopped": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["confirmStatementsStopped"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/triggers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["changeTrigger"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/control/triggers/batch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["changeTriggers"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/health": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readHealth"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/health/details": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["readHealthDetails"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/locations/{location_id}/targets/{target}/capacity": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Live advertisements for a target. A person must pass Plan's target gate before any lookup. */
        get: operations["workerCapacity"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/runs/{run_id}/leases": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["leases"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/livez": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The process answers; nothing else is checked. */
        get: operations["livez"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /**
         * @description Why a tick ended before its function's answer was committed.
         * @enum {string}
         */
        AbandonReason: "unanswered" | "superseded" | "republished" | "paused" | "cursor_reset" | "leader_changed" | "skipped";
        /** @description Marks a run as handled for everyone who can see it, or withdraws the mark; retried with the same event ID it applies once. */
        AcknowledgementRequest: {
            acknowledged: boolean;
            /** Format: uuid */
            event_id: string;
            /** Format: uuid */
            run_id: string;
        };
        /**
         * @description Closed permission vocabulary; unknown actions fail deserialization.
         * @enum {string}
         */
        Action: "view" | "view.evidence" | "job.run" | "run.cancel" | "run.rerun" | "run.rewrite_history" | "run.prioritise" | "run.vars" | "run.janitor" | "trigger.toggle" | "sensor.reset_cursor" | "run.adhoc" | "location.republish" | "snapshot.publish" | "sandbox_worker.connect" | "user.manage" | "role.assign" | "audit.view";
        /**
         * @description Administrator membership and person eligibility share the final-admin invariant.
         * @enum {string}
         */
        AdministratorChange: "grant" | "revoke" | "disable" | "enable";
        ApiErrorBody: {
            cause?: null | components["schemas"]["ErrorCause"];
            code?: null | components["schemas"]["ApiErrorCode"];
            /**
             * Format: uuid
             * @description Existing durable denial audit ID; absent when no decision was recorded.
             */
            decision_id?: string | null;
            error: string;
            /** @description The request body field the refusal names, as a dotted path such as `change.reason_code`. */
            field?: string | null;
            /**
             * Format: uuid
             * @description This request's ID, as the server log and the `x-request-id` header name it.
             */
            request_id?: string | null;
            /**
             * Format: uuid
             * @description The run the refused request addressed.
             */
            run_id?: string | null;
        };
        /**
         * @description Why the server refused a request with a 4xx status other than 401, 403 or 404, whose status already says why and whose body stays minimal.
         * @enum {string}
         */
        ApiErrorCode: "invalid_request" | "malformed_body" | "wrong_shape" | "body_too_large" | "unsupported_media_type" | "conflict" | "not_checking_in" | "unregistered_instance" | "unreadable_snapshot" | "rate_limited" | "release_mismatch" | "other";
        /** @description Where a target's artifact store keeps published snapshots, as configured, and whether the server reached it just now; never its credentials. */
        ArtifactStoreSource: {
            /**
             * Format: int64
             * @description Bytes available to the server on the local filesystem, when known. Not a store quota.
             */
            available_bytes?: number | null;
            /** @description Null for a local folder. */
            bucket?: string | null;
            /**
             * Format: int64
             * @description How long the probe took, in milliseconds.
             */
            check_ms: number;
            /** Format: date-time */
            checked_at: string;
            /** @description `aws`, or the endpoint host of an S3-compatible service; null for a local folder. */
            cloud?: string | null;
            /** @description `file` for a local folder, `s3` for an S3 bucket. */
            kind: string;
            /** @description The key prefix inside the bucket, or the local folder's path. */
            prefix: string;
            /** @description Why the probe failed, as the store said it; null when it answered. */
            problem?: string | null;
            /** @description Whether listing the store's prefix answered within the probe's time limit. */
            reachable: boolean;
            /** @description The S3 region the server signs requests for; null for a local folder. */
            region?: string | null;
            /** @description The location target whose publications the store keeps. */
            target: string;
        };
        /** @description A JSON document an asset project declared, shown as it was published. */
        AssetDocument: Record<string, never>;
        /** @description What an asset location's report says. */
        AssetHealth: {
            /** @enum {string} */
            kind: "heartbeat";
        } | {
            /** Format: int64 */
            generation: number;
            jobs: components["schemas"]["JobConcurrencyCapWarning"][];
            /** @enum {string} */
            kind: "job_concurrency_limit_capped";
        };
        /** @description A person asks `dgn server` to run a published job now; the server resolves the selectors, never the caller. */
        AssetJobRunRequest: {
            /** @description Leave nodes out of the job with `dgn build` selectors. */
            exclude?: string[];
            job_key: string;
            /** Format: uuid */
            location_id: string;
            no_job_settings?: boolean;
            /** Format: int64 */
            priority: number;
            reason: string;
            /** @description Command line values in application order. Only the server resolves amounts. */
            resource_overrides?: string[];
            /** @description Explicit --reuse, independent of each selected job's settings. */
            reuse?: boolean;
            /**
             * Format: uuid
             * @description A new random (UUID v4) or time-ordered (UUID v7) ID; resending it with the same request changes nothing.
             */
            run_id: string;
            /** @description Narrow the job with `dgn build` selectors; only nodes already in the job can remain. */
            select?: string[];
            /** @description The published snapshot to run, at its newest generation; `default` when absent. */
            snapshot?: string | null;
            target: string;
        };
        /**
         * @description An asset target's state: its location worker, if it ever had one, still checks in or has gone quiet.
         * @enum {string}
         */
        AssetLocationState: "healthy" | "not_checking_in";
        /** @description One asset or check of a published snapshot, as a manual run's selectors resolve over it and the node list shows it. */
        AssetNode: {
            check: boolean;
            /** @description Each declared column's upstream columns, as the declaration states them; not derived from its code. */
            column_lineage?: {
                [key: string]: components["schemas"]["ColumnRef"][];
            };
            /** @description The columns its declaration names; empty when it names none, or names them in a shape this release can't read. */
            columns?: components["schemas"]["DeclaredColumn"][];
            /** @description Its definition's fingerprint in this snapshot; a state built from another fingerprint is out of date. */
            definition_hash?: string;
            /** @description Its upstream node keys. */
            depends_on: string[];
            description?: string | null;
            key: string;
            /** @description The project file that declares it, relative to the project root. */
            path?: string | null;
            /** @description A check's severity, `error` or `warn`; null for an asset. */
            severity?: string | null;
            tags: string[];
        };
        /** @description One node of an asset run. */
        AssetNodeRecord: {
            /** Format: date-time */
            ended_at?: string | null;
            error_code?: string | null;
            missing_secret?: string | null;
            node_key: string;
            skipped_because_of?: string | null;
            /** Format: date-time */
            started_at?: string | null;
            status: string;
            /** Format: int64 */
            warning_count?: number;
        };
        /** @description An asset's or check's latest success or failure on the target; a node with neither has no state. */
        AssetNodeState: {
            /** @description The node's definition fingerprint in the snapshot its run built; null when that snapshot no longer lists it. */
            definition_hash?: string | null;
            /** Format: date-time */
            ended_at?: string | null;
            /** @description Latest check outcomes, oldest first, including this one. Absent for assets and individual history rows. */
            recent_outcomes?: string[];
            /** Format: uuid */
            run_id: string;
            /** @description `success` or `failed`. */
            status: string;
        };
        /** @description A location worker's check-in as `dgn server` keeps it: the sensor-polling instance and its target. */
        AssetReport: {
            /** Format: uuid */
            event_id: string;
            health?: components["schemas"]["AssetHealth"];
            /** Format: uuid */
            session_id: string;
            target: string;
        };
        /** @description One event of an asset run. Only resource events include a lease and its unit. */
        AssetRunEvent: {
            /** Format: int64 */
            amount_microunits?: number | null;
            /** Format: int64 */
            attempt?: number | null;
            /** Format: date-time */
            committed_at?: string | null;
            /**
             * Format: int64
             * @description How long a finished preparation step took.
             */
            duration_ms?: number | null;
            event_id: string;
            event_type: string;
            /** Format: uuid */
            host_id?: string | null;
            inputs?: {
                [key: string]: unknown;
            } | null;
            invocation_id: string;
            /** Format: uuid */
            lease_id?: string | null;
            /** Format: int64 */
            leased_bytes?: number | null;
            /** Format: int64 */
            memory_bytes?: number | null;
            /** @description The reason a run ended or a cancel gave. */
            message?: string | null;
            /** @description The node or check the event is about. */
            node_key?: string | null;
            /** Format: date-time */
            occurred_at: string;
            /** @description How the node, check or run ended, for an event that ends one. */
            outcome?: string | null;
            producer?: string | null;
            reason?: string | null;
            reuse_reason?: string | null;
            /** Format: uuid */
            source_run_id?: string | null;
            /** @description The preparation step a step event is about, such as `fetched`. */
            step?: string | null;
            /** Format: int64 */
            storage_id: number;
            unit_id?: string | null;
            /** Format: int64 */
            used_bytes?: number | null;
            version?: string | null;
        };
        /** @description What a run's page follows of one asset run in one read: its events since the cursor given, and its output when asked. */
        AssetRunFollow: {
            /** @description Event metadata oldest first. */
            events: components["schemas"]["AssetRunEvent"][];
            output: components["schemas"]["FollowedOutput"];
        };
        /** @description One asset run's listed nodes. */
        AssetRunNodes: {
            /** @description Every node of the run, rather than only those changed since the version asked about. */
            full: boolean;
            nodes: components["schemas"]["AssetNodeRecord"][];
            /** Format: uuid */
            run_id: string;
        };
        /** @description What an asset run recorded about how it ended; its nodes' printed output is in the run's output index. */
        AssetRunOutput: {
            /** @description The reasons the run's events gave for its ending without success, oldest first. */
            errors: components["schemas"]["AssetRunEvent"][];
        };
        /** @description An asset run as listings show it. */
        AssetRunRecord: {
            cancel_forced?: boolean;
            cancel_reason?: string | null;
            /** Format: date-time */
            cancel_requested_at?: string | null;
            cancelled_by?: string | null;
            canceller_name?: string | null;
            /** Format: date-time */
            ended_at?: string | null;
            git_branch?: string | null;
            git_dirty?: boolean | null;
            git_revision?: string | null;
            job_key?: string | null;
            kind: components["schemas"]["RunKind"];
            /** Format: int64 */
            last_event_storage_id: number;
            /** Format: date-time */
            last_heartbeat_at?: string | null;
            /** Format: date-time */
            launched_at?: string | null;
            /** Format: uuid */
            location_id: string;
            /**
             * Format: int64
             * @description The generation of that name the run builds.
             */
            name_generation?: number | null;
            node_counts_json: {
                [key: string]: number;
            };
            not_waited_for?: components["schemas"]["NotWaitedFor"][];
            origin: components["schemas"]["RunOrigin"];
            /** Format: uuid */
            parent_run_id?: string | null;
            /** Format: int64 */
            priority: number;
            queue?: null | components["schemas"]["RunQueueState"];
            /** Format: date-time */
            queued_at: string;
            /**
             * Format: int64
             * @description The generation of that name the run was queued on, when it started on a newer one.
             */
            queued_generation?: number | null;
            reason_code?: null | components["schemas"]["RunReasonCode"];
            requested_by: string;
            requester_name?: string | null;
            /** Format: uuid */
            rerun_of_run_id?: string | null;
            /** Format: uuid */
            root_run_id: string;
            /** Format: uuid */
            run_id: string;
            run_process_stop?: null | components["schemas"]["RunProcessStop"];
            /** @description The nodes the run selected when it was queued. */
            selection?: string[];
            skipped_versions?: components["schemas"]["SkippedVersion"][];
            /** Format: int64 */
            snapshot_generation?: number | null;
            /** Format: uuid */
            snapshot_id: string;
            /** @description The name the run's snapshot was published under, such as `default` or a branch's name. */
            snapshot_name?: string | null;
            /** Format: date-time */
            started_at?: string | null;
            status: components["schemas"]["RunStatus"];
            status_reason?: string | null;
            /** Format: date-time */
            stopping_until?: string | null;
            target: string;
            /** Format: uuid */
            tick_id?: string | null;
            /** Format: uuid */
            trigger_id?: string | null;
            trigger_name?: string | null;
            waiting_for?: components["schemas"]["NodeWait"][];
        };
        /** @description A sensor: the function the location runs, and the condition that wakes it. */
        AssetSensor: {
            code_hash: string;
            declared_at?: null | components["schemas"]["DeclaredAt"];
            default_status?: components["schemas"]["TriggerStatus"];
            description: string;
            /** @description The decorated function's name, such as `orders_failed`. */
            function: string;
            /** Format: int32 */
            minimum_interval_seconds: number;
            on_resume?: null | components["schemas"]["SensorResume"];
            /** @description The targets the declaration is limited to; empty for every target. */
            targets?: string[];
            /**
             * Format: int32
             * @description How long one call of the function may take before its tick fails.
             */
            timeout_seconds: number;
            /** @description `None` polls every `minimum_interval_seconds`. */
            when?: unknown;
        };
        /** @description The values asset selectors take in one snapshot, with how many nodes each selects. */
        AssetVocabulary: {
            /** @description Node kinds, `asset` and `check`, with how many of each. */
            kinds: components["schemas"]["VocabularyEntry"][];
            /** @description Asset and check names, one node each. */
            names: components["schemas"]["VocabularyEntry"][];
            /**
             * Format: uuid
             * @description The publication described; `None` before the first one.
             */
            snapshot_id?: string | null;
            /** @description `tag:` values: the assets and checks with each tag. */
            tags: components["schemas"]["VocabularyEntry"][];
        };
        /** @description A condition whose latest acknowledgement event marks it handled. */
        AttentionAcknowledgement: {
            /** Format: date-time */
            acknowledged_at: string;
            /** @description The person's name, or the audit actor when the person no longer exists. */
            acknowledged_by: string;
            /**
             * Format: uuid
             * @description The acknowledging audit event, which a withdrawal can name.
             */
            event_id: string;
            key: string;
            shape: unknown;
            /**
             * Format: date-time
             * @description When the acknowledgement lapses even if the condition never changes; none without a time limit.
             */
            until?: string | null;
        };
        /** @description Marks an ongoing condition handled as it looks now, or withdraws that; an event ID applies once. */
        AttentionAcknowledgementRequest: {
            acknowledged: boolean;
            /** Format: uuid */
            event_id: string;
            /** @description The condition's kind and subject, stable while it lasts, such as `stale_sources`. */
            key: string;
            /** @description Why, when it isn't a person's own choice, such as a withdrawal once the condition cleared. */
            reason?: string | null;
            /** @description What the condition looks like, as a JSON object of at most 8 KiB that later states are compared with. */
            shape: unknown;
            /**
             * Format: uuid
             * @description For a withdrawal, the acknowledgement event it withdraws: it applies only while that is still the latest.
             */
            withdraws?: string | null;
        };
        /** @description A target's condition acknowledgements, and how long one lasts while its condition is unchanged. */
        AttentionAcknowledgements: {
            acknowledgements: components["schemas"]["AttentionAcknowledgement"][];
            /**
             * Format: int64
             * @description The server's `attention_snooze` in seconds; none when acknowledgements have no time limit.
             */
            snooze_seconds?: number | null;
        };
        AuthenticationDenial: {
            error: string;
            /** Format: uuid */
            request_id: string;
        };
        /** @description Every instance of this location target has missed two check-ins. */
        BrokenLocation: {
            /** Format: date-time */
            last_seen_at: string;
            /** Format: uuid */
            location_id: string;
            location_name: string;
            target: string;
            /** @description The host's tier for a target that stopped checking in. */
            tier: components["schemas"]["ProblemTier"];
        };
        /** @enum {string} */
        BuiltinRole: "viewer" | "operator" | "developer" | "admin";
        /** @description Calendar timing only. The callback, source and raw errors stay private. */
        CalendarProgress: {
            /** Format: date-time */
            evaluated_through: string;
            failure?: string | null;
            /** Format: int64 */
            generation: number;
            /** Format: date-time */
            horizon_end?: string | null;
            /** Format: uuid */
            location_id: string;
            location_name: string;
            name: string;
            /** Format: date-time */
            next_due_at?: string | null;
            /** Format: date-time */
            pending_since?: string | null;
            /** Format: date-time */
            recent_heartbeat?: string | null;
            /** Format: date-time */
            refresh_at: string;
            /** Format: date-time */
            renewed_at?: string | null;
            /** Format: date-time */
            retry_at?: string | null;
            target: string;
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description A person's cancel of a member job inside its group run, while the member is still queued or running. */
        CancelMemberRequest: {
            /** Format: uuid */
            event_id: string;
            /** @description Kill the member's run process now instead of waiting for it to stop; only while the member is already being cancelled. */
            force?: boolean;
            /** Format: uuid */
            job_group_run_id: string;
            job_key: string;
            reason: string;
        };
        /** @description Browser cancellation cannot supply an actor, claim or lifecycle transition. */
        CancelRunRequest: {
            /** Format: uuid */
            event_id: string;
            /** @description Kill the run process now instead of waiting for it to stop; only while the run is already being cancelled. */
            force?: boolean;
            reason: string;
            /** Format: uuid */
            run_id: string;
        };
        /** @description SSE invalidation topics; `all` means refetch the authorized REST resources. */
        ChangeNotice: {
            /** @description Person feeds only: changed rows as returned by the checks listing. Refetch if absent. */
            checks?: unknown[] | null;
            /** @description `node_status` only: too many nodes changed, or the snapshot or changed build is new; refetch node states. */
            full?: boolean | null;
            /**
             * Format: int64
             * @description `node_status` only: the version this change applies to; refetch node states when it is not yours.
             */
            previous_version?: number | null;
            /** @description `node_status` only: the nodes whose state changed, absent when `full` is set. */
            states?: {
                [key: string]: components["schemas"]["Value"];
            } | null;
            topic: string;
            /**
             * Format: int64
             * @description `node_status` only: the state version after this change.
             */
            version?: number | null;
        };
        CliLoginApprovalRequest: {
            approve: boolean;
            browser_code: string;
        };
        CliLoginClaimRequest: {
            client_secret: string;
            /** Format: uuid */
            flow_id: string;
        };
        CliLoginSessionResponse: {
            bearer: string;
            identity: components["schemas"]["SessionIdentity"];
        };
        CliLoginStartRequest: {
            client_hash: string;
        };
        /** @description One column of a changed node: `added`, `removed` or `changed`, with its type or its type change as `detail`. */
        ColumnChange: {
            change_kind: string;
            detail: string;
            name: string;
        };
        /** @description An upstream column a declared column reads: the node as the declaration names it (a bare asset name such as `orders`) and its column. */
        ColumnRef: {
            column: string;
            node: string;
        };
        /** @description One component's details for administrators: where it is, each cause's message, and the failed requests. */
        ComponentDetails: {
            component: components["schemas"]["HealthComponent"];
            error_chain: string[];
            /** @description The control database's host and port. */
            host?: string | null;
            /** Format: uuid */
            location_id?: string | null;
            request_ids: string[];
            /** @description The control database's writer held longer than a location's progress ping interval in this server, such as `/api/locations/{location_id}/targets/{target}/metadata has held the writer lock for 12 s`. */
            writer_hold?: string | null;
            writer_summary?: null | components["schemas"]["WriterSummary"];
        };
        /** @description One component as anyone may see it: its state, since when, and a short reason. */
        ComponentHealth: {
            case?: null | components["schemas"]["ControlCauseCase"];
            component: components["schemas"]["HealthComponent"];
            /** Format: date-time */
            last_failure?: string | null;
            /**
             * Format: date-time
             * @description When it last worked; for a location, its last report.
             */
            last_success?: string | null;
            /**
             * Format: uuid
             * @description The location this row is about.
             */
            location_id?: string | null;
            /** @description What people call it: "Control database", "Scheduler", or a location's name. */
            name: string;
            reason?: string | null;
            /**
             * Format: date-time
             * @description When it stopped being healthy.
             */
            since?: string | null;
            status: components["schemas"]["HealthStatus"];
        };
        ConfirmRetry: {
            plan: components["schemas"]["RetryPlan"];
            request: components["schemas"]["RetryMemberRequest"];
        };
        /** @description A person's confirmation that a lost run's warehouse statements stopped, which clears every node it still blocks. */
        ConfirmStoppedRequest: {
            /** @description Where the person confirmed it, recorded with the confirmation; `api` when not given. */
            from?: components["schemas"]["ConfirmedFrom"];
            reason: string;
        };
        /**
         * @description Where a person confirmed a lost run's statements stopped.
         * @enum {string}
         */
        ConfirmedFrom: "ui" | "cli" | "api";
        /** @description The nodes a confirmation cleared, and whether it was new; a replay clears nothing more. */
        ConfirmedStopped: {
            applied: boolean;
            node_keys: string[];
        };
        /** @description What the UI needs first: how people sign in, and what this person may see and do. */
        ControlBootstrap: {
            access: components["schemas"]["PersonAccess"];
            /** @description The display name a trusted proxy reported for this request, if it reports one. */
            display_name?: string | null;
            /** @description The email address a trusted proxy reported for this request, if it reports one. */
            email?: string | null;
            login_mode: components["schemas"]["LoginMode"];
            /** @description Where signing out goes when a trusted proxy owns the sign-in; absent means no sign-out link. */
            logout_url?: string | null;
            /** @description The signed-in person's own UI preferences. */
            preferences: components["schemas"]["PersonPreferences"];
            /** @description The running version of the host. */
            version: string;
        };
        /**
         * @description Which kind of control database failure an error is; the sentence people read follows from it.
         * @enum {string}
         */
        ControlCauseCase: "name_lookup" | "unreachable" | "login_rejected" | "no_free_connections" | "restarting" | "pool_exhausted" | "locked" | "session_cut_off" | "other";
        /** @description An asset's or check's success or failure in one run, as the node states and check results show it. */
        DecidedNode: components["schemas"]["AssetNodeState"] & {
            node_key: string;
        };
        /** @description A declaration's own source as written: a job or group file, a schedule's table, a sensor's decorated function. */
        DeclarationSource: {
            code: string;
            /**
             * Format: int32
             * @description The line `code` starts on.
             */
            line: number;
            /** @description Relative to the project root. */
            source_file: string;
        };
        /** @description Where a declaration was written, relative to the project root. */
        DeclaredAt: {
            /** Format: int32 */
            line: number;
            path: string;
        };
        /** @description A column an asset's declaration names. */
        DeclaredColumn: {
            description?: string | null;
            name: string;
            nullable?: boolean | null;
            type?: string | null;
        };
        /** @description The node one item of a discovered set became under one `for_each` asset. */
        DiscoveredNodeReadback: {
            /** @description The item's arguments; one that is not a string reads as its JSON text. */
            args: {
                [key: string]: string;
            };
            asset: string;
            /** @description The node key, `asset:<asset>[<item>]`. */
            key: string;
            /** @description The item's ID, or `*` for the placeholder of a set that never succeeded. */
            step: string;
        };
        /** @description The discovered sets of a target's current snapshot; empty when it saved none. */
        DiscoveredReadback: {
            /** Format: int64 */
            generation: number;
            /** Format: date-time */
            published_at: string;
            sets: components["schemas"]["DiscoveredSetReadback"][];
            /** Format: uuid */
            snapshot_id: string;
        };
        /** @description One discovered set of the current snapshot, as a deploy reads it back. */
        DiscoveredSetReadback: {
            /** @description The `for_each` assets that read the set. */
            assets: string[];
            /** Format: int64 */
            check_every_seconds?: number | null;
            digest?: string | null;
            error?: string | null;
            /** Format: date-time */
            fetched_at?: string | null;
            /** Format: int64 */
            items: number;
            /** Format: date-time */
            last_good_at?: string | null;
            name: string;
            /** @description The node each served item became under each of `assets`, or each asset's placeholder. */
            nodes: components["schemas"]["DiscoveredNodeReadback"][];
            status: components["schemas"]["DiscoveredSetStatus"];
            /** @description The tags of the result the set serves (its newest, or its last good one), each as text. */
            tags: {
                [key: string]: string;
            };
        };
        /**
         * @description How a set's newest attempt went.
         * @enum {string}
         */
        DiscoveredSetStatus: "ok" | "failed" | "never";
        /** @description A calendar whose pending past-due times a republish dropped, because its previous definition can't be read; it clears at its next successful tick. */
        DroppedCalendarTimes: {
            /** Format: date-time */
            dropped_at: string;
            /** Format: uuid */
            location_id: string;
            location_name: string;
            name: string;
            target: string;
            /** @description Always `needs_attention`. */
            tier: components["schemas"]["ProblemTier"];
            /** @description The times that were due by the republish but never ticked, oldest first. */
            times: string[];
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description A control database failure as an error response names it: its case and since when it has been failing. */
        ErrorCause: {
            case: components["schemas"]["ControlCauseCase"];
            /** Format: date-time */
            since: string;
        };
        ExternalIdentityResponse: {
            csrf_token: string;
            /** Format: date-time */
            expires_at: string;
            /** Format: uuid */
            principal_id: string;
            /** Format: uuid */
            session_id: string;
        };
        /** @description The newest load a location reported failing after the current publication. */
        FailedDeploy_NoExtra: Record<string, never> & {
            /** Format: date-time */
            attempted_at: string;
            error?: string | null;
            git_revision?: string | null;
            image_id?: string | null;
        };
        /** @description An event webhook this server can't deliver to: since when, and why; its events stay queued. */
        FailingForwarding: {
            /** Format: date-time */
            last_success_at?: string | null;
            /** @description Such as `Platform event forwarding`. */
            name: string;
            reason: string;
            /** Format: date-time */
            since: string;
        };
        /** @description A checking-in location whose latest report says it is failing, and what it serves instead. */
        FailingLocation_AssetLocationState: {
            /** @description What failed, redacted; absent when an older location reported no text. */
            error?: string | null;
            /**
             * Format: date-time
             * @description When the failure was reported.
             */
            failed_at: string;
            /** Format: uuid */
            location_id: string;
            location_name: string;
            serving?: null | components["schemas"]["SnapshotRecord"];
            /**
             * @description An asset target's state: its location worker, if it ever had one, still checks in or has gone quiet.
             * @enum {string}
             */
            state: "healthy" | "not_checking_in";
            target: string;
            /** @description Whether the failure stops runs, by the host's tier of `state`. */
            tier: components["schemas"]["ProblemTier"];
        };
        /** @description A run and the runs its page shows beside it (its group run, member runs, the run it reruns and its reruns), changed since a version. */
        FamilyPage_AssetRunRecord: {
            /** @description Whether `runs` holds every run of the family: the answer to a read without `since`, or with one newer than `version`. */
            full: boolean;
            /** @description Every run of the family, newest first; a run the page holds that is not here is gone. */
            run_ids: string[];
            /** @description Newest first: every run in a full answer, otherwise each run whose version moved past `since`. */
            runs: {
                cancel_forced?: boolean;
                cancel_reason?: string | null;
                /** Format: date-time */
                cancel_requested_at?: string | null;
                cancelled_by?: string | null;
                canceller_name?: string | null;
                /** Format: date-time */
                ended_at?: string | null;
                git_branch?: string | null;
                git_dirty?: boolean | null;
                git_revision?: string | null;
                job_key?: string | null;
                kind: components["schemas"]["RunKind"];
                /** Format: int64 */
                last_event_storage_id: number;
                /** Format: date-time */
                last_heartbeat_at?: string | null;
                /** Format: date-time */
                launched_at?: string | null;
                /** Format: uuid */
                location_id: string;
                /**
                 * Format: int64
                 * @description The generation of that name the run builds.
                 */
                name_generation?: number | null;
                node_counts_json: {
                    [key: string]: number;
                };
                not_waited_for?: components["schemas"]["NotWaitedFor"][];
                origin: components["schemas"]["RunOrigin"];
                /** Format: uuid */
                parent_run_id?: string | null;
                /** Format: int64 */
                priority: number;
                queue?: null | components["schemas"]["RunQueueState"];
                /** Format: date-time */
                queued_at: string;
                /**
                 * Format: int64
                 * @description The generation of that name the run was queued on, when it started on a newer one.
                 */
                queued_generation?: number | null;
                reason_code?: null | components["schemas"]["RunReasonCode"];
                requested_by: string;
                requester_name?: string | null;
                /** Format: uuid */
                rerun_of_run_id?: string | null;
                /** Format: uuid */
                root_run_id: string;
                /** Format: uuid */
                run_id: string;
                run_process_stop?: null | components["schemas"]["RunProcessStop"];
                /** @description The nodes the run selected when it was queued. */
                selection?: string[];
                skipped_versions?: components["schemas"]["SkippedVersion"][];
                /** Format: int64 */
                snapshot_generation?: number | null;
                /** Format: uuid */
                snapshot_id: string;
                /** @description The name the run's snapshot was published under, such as `default` or a branch's name. */
                snapshot_name?: string | null;
                /** Format: date-time */
                started_at?: string | null;
                status: components["schemas"]["RunStatus"];
                status_reason?: string | null;
                /** Format: date-time */
                stopping_until?: string | null;
                target: string;
                /** Format: uuid */
                tick_id?: string | null;
                /** Format: uuid */
                trigger_id?: string | null;
                trigger_name?: string | null;
                waiting_for?: components["schemas"]["NodeWait"][];
            }[];
            /**
             * Format: int64
             * @description The version this answer brings the page to: the newest storage ID of an event of any of these runs. Pass it as `since` on the next read.
             */
            version: number;
        };
        /** @description A run's output as a follow read found it. */
        FollowedOutput: {
            /** @enum {string} */
            state: "not_asked";
        } | {
            /** @enum {string} */
            state: "not_kept";
        } | {
            /** @enum {string} */
            state: "refused";
        } | {
            index: components["schemas"]["RunOutputIndex"];
            page: components["schemas"]["OutputPage"];
            /** @enum {string} */
            state: "read";
        } | {
            reason: string;
            /** @enum {string} */
            state: "failed";
        };
        /** @description A role every member of an SSO group holds. */
        GroupRole: {
            group_name: string;
            /** Format: uuid */
            location_id?: string | null;
            role_key: string;
            target?: string | null;
        };
        /**
         * @description A part of the server whose health is reported.
         * @enum {string}
         */
        HealthComponent: "server" | "control_database" | "scheduler" | "location" | "event_forwarding" | "sandbox_worker";
        /** @description `GET /api/health/details`: what administrators see beside the public report. */
        HealthDetails: {
            components: components["schemas"]["ComponentDetails"][];
        };
        /** @description `GET /api/health`: every component's state, readable without signing in and without the control database. */
        HealthReport: {
            /** Format: date-time */
            checked_at: string;
            components: components["schemas"]["ComponentHealth"][];
            /**
             * Format: int64
             * @description Milliseconds since this scheduler acquired or renewed leadership.
             */
            lease_age_ms?: number | null;
            /**
             * Format: int64
             * @description How often a client should ask again while the server isn't healthy, in seconds.
             */
            retry_seconds: number;
            server: components["schemas"]["ServerSummary"];
            /** @description The worst component's: unavailable when the control database is, degraded when anything else isn't healthy. */
            status: components["schemas"]["HealthStatus"];
            /**
             * Format: int64
             * @description Elapsed milliseconds of the current local writer turn, if any.
             */
            writer_held_ms?: number | null;
        };
        /**
         * @description How a component, or the server as a whole, stands.
         * @enum {string}
         */
        HealthStatus: "healthy" | "degraded" | "unavailable";
        /** @description The control store's installation and schema, as recorded when it was created. */
        InstallationRecord: {
            /** Format: date-time */
            installed_at: string;
            /** Format: date-time */
            schema_applied_at: string;
            /** @description Digest of the schema; a server starts only on the exact schema it creates. */
            schema_checksum: string;
            storage: components["schemas"]["StorageKind"];
            /**
             * Format: int64
             * @description The database's size on disk now: SQLite's main file, or the whole PostgreSQL database.
             */
            store_bytes: number;
        };
        /** @description A service account with a key that is returned only this once; the store keeps only its hash. */
        IssuedServiceKey: {
            account: components["schemas"]["ServiceAccountSummary"];
            key: string;
        };
        /** @description A job or group asking for more of a job concurrency limit than this server's cap, so it runs alone in that job concurrency limit. */
        JobConcurrencyCapWarning: {
            /** Format: int32 */
            amount: number;
            /** Format: int32 */
            cap: number;
            job_concurrency_limit: string;
            job_key: string;
            kind: components["schemas"]["RunKind"];
            /** @description Such as "job X takes 3 of job concurrency limit warehouse_heavy; this server caps it at 1, so it runs alone in that job concurrency limit". */
            message: string;
        };
        /** @description A job concurrency limit a job takes: its slots, the job concurrency limit, and the other jobs and groups taking it. */
        JobConcurrencyLimitUse: {
            /**
             * Format: int32
             * @description The slots the job asks for.
             */
            amount: number;
            /**
             * Format: int32
             * @description This server's `job_concurrency_caps` entry for the location and target; absent when it sets none.
             */
            cap?: number | null;
            /** @description The job asks for more slots than `server_limit`, so on this server it takes the whole job concurrency limit. */
            clamped: boolean;
            job_concurrency_limit: string;
            /**
             * Format: int32
             * @description The project's limit on the target.
             */
            limit: number;
            /**
             * Format: int32
             * @description The limit on this server: the project's limit, lowered to the cap.
             */
            server_limit: number;
            shared_with: string[];
        };
        /** @description One job or group as declared, for a person who may list the target. */
        JobDetailRecord_AssetDocument_Vec_AssetDocument: {
            /**
             * Format: int64
             * @description The job's own `concurrency` setting, nodes building at once in a run; absent uses the project's.
             */
            concurrency?: number | null;
            /** @description The cursor type every selected cursor node shares; absent when none has a cursor or types differ. */
            cursor_type?: string | null;
            declaration?: null | components["schemas"]["DeclarationSource"];
            declared_at?: null | components["schemas"]["DeclaredAt"];
            description: string;
            exclude?: string | null;
            /** @description The job's own `ignore_audit_failures` setting; absent uses the target's, then the project's. */
            ignore_audit_failures?: boolean | null;
            /** @description Each job concurrency limit the job takes, by job concurrency limit name. */
            job_concurrency_limits: components["schemas"]["JobConcurrencyLimitUse"][];
            job_key: string;
            kind: components["schemas"]["RunKind"];
            /** @description The groups this job belongs to. */
            member_of: string[];
            /** @description A group's member jobs in run order; empty for a job. */
            members: components["schemas"]["JobMember"][];
            on_failure?: null | components["schemas"]["OnFailure"];
            overlap: components["schemas"]["Overlap"];
            owner?: string | null;
            resolved_concurrency?: null | components["schemas"]["ResolvedConcurrency"];
            select?: string | null;
            selection: string[];
            /** @description The settings a run executes with, as the host shows them. */
            settings: {
                [key: string]: unknown;
            };
            /** Format: uuid */
            snapshot_id: string;
            /** @description Empty when the declaration applies to every target. */
            targets: string[];
            variables: Record<string, never>[];
            /** @description A JSON document an asset project declared, shown as it was published. */
            work: Record<string, never>;
        };
        /** @description One root failure of a group run: a failed member job's failed node, and what was held back because of it. */
        JobGroupRootFailure: {
            /** @description The other member jobs holding a node skipped because of it, by key. */
            blocked_jobs: string[];
            /** Format: int64 */
            blocked_node_count: number;
            /** @description The first 20 nodes skipped because of it, or left unrun in its job, by key. */
            blocked_nodes: string[];
            job_key: string;
            /** @description Null when the job failed before any node, such as when its project couldn't load. */
            node_key?: string | null;
        };
        JobMember: {
            job_key: string;
            not_before?: null | components["schemas"]["StartBy"];
            /** @description Members upstream of it by lineage that it does not wait for, by `wait_for = { exclude }`; `reasons` names their links too. */
            not_waited_for: string[];
            /** @description Node by node, why it waits for each of `waits_for`; a wait with none follows lineage through another member. */
            reasons: components["schemas"]["WaitReason"][];
            start_by?: null | components["schemas"]["StartBy"];
            /** @description Members this one waits for, from the lineage between their nodes. */
            waits_for: string[];
        };
        /** @description What a job run request would run if it were sent now, without queuing anything. */
        JobPlanResponse: {
            /**
             * Format: int64
             * @description That snapshot's generation of its name.
             */
            generation?: number | null;
            /** @description Each selected node's declared inputs and whether this run selects them. */
            inputs: {
                [key: string]: {
                    [key: string]: string;
                };
            };
            /**
             * Format: uuid
             * @description The run still waiting on the same named snapshot that the same build request would join instead of queuing its own.
             */
            joins?: string | null;
            /** @description Before and after requests and the reasons for applying or skipping each value. */
            resource_overrides?: {
                [key: string]: unknown;
            };
            /** @description Requests declared by selected assets, keyed by node. */
            resources?: {
                [key: string]: unknown;
            };
            /** @description Estimates from published definitions and visible history, never a promise of a cache hit. */
            reuse: {
                [key: string]: components["schemas"]["ReuseEstimate"];
            };
            /** @description The nodes the run would build, in key order. */
            selection: string[];
            /**
             * Format: uuid
             * @description The snapshot the run would start on: the newest generation of the requested name.
             */
            snapshot_id: string;
            /** @description Selected nodes whose requests cannot fit on any one compatible host. */
            unplaceable?: string[];
            /** @description Why each unplaceable node cannot run, keyed by node. */
            unplaceable_reasons?: {
                [key: string]: string;
            };
        };
        /** @description A job or group of the current published snapshot. Settings are left out of person reads. */
        JobRecord_AssetDocument: {
            /**
             * Format: int64
             * @description The job's own `concurrency` setting, nodes building at once in a run; absent uses the project's.
             */
            concurrency?: number | null;
            declared_at?: null | components["schemas"]["DeclaredAt"];
            description: string;
            /** @description The job's own `ignore_audit_failures` setting; absent uses the target's, then the project's. */
            ignore_audit_failures?: boolean | null;
            /** @description Each job concurrency limit the job takes, by job concurrency limit name. */
            job_concurrency_limits: components["schemas"]["JobConcurrencyLimitUse"][];
            job_key: string;
            /** @description `job` or `job_group`; a group's selection is the union of its member jobs' selections. */
            kind: components["schemas"]["RunKind"];
            on_failure?: null | components["schemas"]["OnFailure"];
            overlap: components["schemas"]["Overlap"];
            owner?: string | null;
            resolved_concurrency?: null | components["schemas"]["ResolvedConcurrency"];
            /** @description A job's selectors as written; absent for a group and for snapshots published before they were recorded. */
            select?: string | null;
            selection: string[];
            /** Format: uuid */
            snapshot_id: string;
            /** @description A JSON document an asset project declared, shown as it was published. */
            work: Record<string, never>;
        };
        /** @description What a job run request did: the run that builds what it asked for, and whether that run was queued now. */
        JobRunResponse: {
            /** @description False when the same run ID already queued the same request, or when the request joined a run still waiting on the same named snapshot. */
            applied: boolean;
            /**
             * Format: uuid
             * @description The request's own run, or the waiting run it joined.
             */
            run_id: string;
        };
        /** @description A job's own value for a variable. */
        JobVariableValue: {
            job: string;
            value: unknown;
        };
        /** @description One grant to a node attempt. The session, not the unit name, identifies its owner. */
        Lease: {
            /** Format: int64 */
            amount_microunits: number;
            /** Format: int64 */
            attempt: number;
            /** Format: date-time */
            expires_at: string;
            /** Format: uuid */
            lease_id: string;
            /** Format: int64 */
            memory_bytes: number;
            node_key: string;
            unit_id: string;
        };
        /** @description One current target a person may view, with the actions they hold on it. */
        LocationAccess: {
            actions: components["schemas"]["Action"][];
            /** Format: uuid */
            location_id: string;
            name: string;
            target: string;
        };
        /** @description A target's health verdict: its worst open fact and its tier, none when nothing is open. */
        LocationVerdict_ProblemFact: {
            /**
             * @description The open facts the server detects about a target, worst first; a host's own facts take these in the same order.
             * @enum {string}
             */
            fact: "not_checking_in" | "work_refused" | "schedule_overdue" | "trigger_skipped" | "calendar_low" | "calendar_times_dropped" | "sensor_rechecked" | "event_skipped" | "healthy";
            tier?: null | components["schemas"]["ProblemTier"];
        };
        /** @description A location's report that it is still working on a claimed plan or republish. */
        LocationWorkProgress: {
            /** Format: uuid */
            claim_id: string;
            /** Format: uuid */
            session_id: string;
            step: string;
        };
        /**
         * @description How people sign in to this server.
         * @enum {string}
         */
        LoginMode: "password" | "trusted_proxy" | "oidc" | "disabled" | "keys";
        /** @description How a server without a session is signed in to, answered before sign-in only where people can't. */
        LoginModeAnswer: {
            login_mode: components["schemas"]["LoginMode"];
        };
        /** @description Nodes a lost run blocks while its warehouse statements may still write them, until they clear by themselves or a person confirms its statements stopped. */
        LostRunBlock: {
            /**
             * Format: date-time
             * @description When the nodes clear by themselves.
             */
            clears_at: string;
            /**
             * Format: date-time
             * @description When the scheduler ended the run because its run process was lost.
             */
            lost_at: string;
            node_keys: string[];
            /**
             * Format: uuid
             * @description The lost run.
             */
            run_id: string;
            /** @description Who its run process wrote as, as its host reported it, such as a database user whose history shows whether its writes stopped; absent when the host reported none. */
            writer?: string | null;
        };
        /** @description What a run's page offers to confirm stopped: the lost runs still blocking the nodes this run failed for them, and the nodes this run, if lost, still blocks. */
        LostRunBlocks: {
            /** @description Each lost run still blocking nodes this run failed with `R015`. */
            blocked_by: components["schemas"]["LostRunBlock"][];
            blocking?: null | components["schemas"]["LostRunBlock"];
        };
        /** @description A running calendar schedule whose last date is at most a day away, or which has none left. */
        LowCalendar: {
            /**
             * Format: date-time
             * @description The calendar's last date; absent when none are left.
             */
            horizon_end?: string | null;
            /** Format: uuid */
            location_id: string;
            location_name: string;
            name: string;
            /**
             * Format: date-time
             * @description When the location next works out the calendar's dates.
             */
            refresh_at: string;
            target: string;
            /** @description Always `needs_attention`. */
            tier: components["schemas"]["ProblemTier"];
            /** Format: uuid */
            trigger_id: string;
        };
        MutationResponse: {
            applied: boolean;
        };
        NamedNode: {
            code?: null | components["schemas"]["NodeCode"];
            runs: components["schemas"]["NodeRunRecord"][];
        };
        /** @description Only definitions and results of the chosen name. No schedule or sensor state is active here. */
        NamedProject: {
            jobs: components["schemas"]["JobDetailRecord_AssetDocument_Vec_AssetDocument"][];
            nodes: components["schemas"]["AssetNode"][];
            providers: components["schemas"]["ProviderRecord"][];
            schedules: {
                [key: string]: components["schemas"]["TriggerDefinition"];
            };
            sensors: {
                [key: string]: components["schemas"]["AssetSensor"];
            };
            /** Format: uuid */
            snapshot_id: string;
            states: {
                [key: string]: components["schemas"]["AssetNodeState"];
            };
            vocabulary: components["schemas"]["AssetVocabulary"];
        };
        /** @description A service account to add: its name, what uses it, and its built-in role everywhere. */
        NewServiceAccount: {
            description?: string | null;
            name: string;
            role: components["schemas"]["BuiltinRole"];
        };
        /** @description What a host that shows nothing beside its node states adds to them. */
        NoExtra: Record<string, never>;
        /** @description A node's source as the current snapshot published it: its file, the lines it spans and their text. */
        NodeCode: {
            /** Format: int32 */
            end_line: number;
            /** Format: int32 */
            line: number;
            path: string;
            /** @description The node's own lines, `line` through `end_line`. */
            source: string;
        };
        /** @description One line a node logged with `ctx.log`. */
        NodeLogLine: {
            level: string;
            /** Format: date-time */
            logged_at: string;
            message: string;
            node_key: string;
        };
        /** @description How much one node printed: its lines, numbered across both streams, and its bytes. */
        NodeOutputSummary: {
            /** Format: int64 */
            line_count: number;
            /** @description The node key, or `run` for lines printed outside any node. */
            node_key: string;
            /** Format: int64 */
            stderr_lines: number;
            /** Format: int64 */
            stdout_lines: number;
            /** Format: int64 */
            text_bytes: number;
        };
        /** @description One build attempt of a node by a run in this target; the same metadata as the run's node list. */
        NodeRunRecord: {
            /** Format: date-time */
            ended_at?: string | null;
            error_code?: string | null;
            job_key?: string | null;
            /** Format: date-time */
            queued_at: string;
            /** Format: int64 */
            rows_affected?: number | null;
            /** Format: uuid */
            run_id: string;
            skipped_because_of?: string | null;
            /** Format: date-time */
            started_at?: string | null;
            status: string;
            /**
             * Format: int64
             * @description Rows in a table the build rebuilt, counted after it; None for other builds.
             */
            table_rows?: number | null;
        };
        /** @description Every current node's state at one version, with what the host shows beside them; `snapshot_id` is null before the first publication. */
        NodeStatesRecord_AssetNodeState_NoExtra: Record<string, never> & {
            /** Format: uuid */
            snapshot_id?: string | null;
            states: {
                [key: string]: {
                    /** @description The node's definition fingerprint in the snapshot its run built; null when that snapshot no longer lists it. */
                    definition_hash?: string | null;
                    /** Format: date-time */
                    ended_at?: string | null;
                    /** @description Latest check outcomes, oldest first, including this one. Absent for assets and individual history rows. */
                    recent_outcomes?: string[];
                    /** Format: uuid */
                    run_id: string;
                    /** @description `success` or `failed`. */
                    status: string;
                };
            };
            /** Format: int64 */
            version: number;
        };
        /** @description A node a claimed run waits for and the run holding it, unnamed when that run is in another location or target. */
        NodeWait: {
            /** @description The holding run's job, in a run listing; absent for a run of no job, a holder that isn't named, and in the run's log. */
            job_key?: string | null;
            kind?: null | components["schemas"]["NodeWaitKind"];
            node_key: string;
            /** Format: date-time */
            requested_at?: string | null;
            /** Format: uuid */
            run_id?: string | null;
        };
        /** @enum {string} */
        NodeWaitKind: "capacity_busy";
        /** @description An upstream member a group member reads without waiting for, by `wait_for = { exclude }`, as it stood when the member was claimed: its latest attempt in the group run and that attempt's status, both absent when it had none. */
        NotWaitedFor: {
            job_key: string;
            /** Format: uuid */
            run_id?: string | null;
            status?: null | components["schemas"]["RunStatus"];
        };
        /** @description One report as the server received it. */
        Observation_AssetReport: {
            /** Format: date-time */
            received_at: string;
            /** @description A location worker's check-in as `dgn server` keeps it: the sensor-polling instance and its target. */
            report: {
                /** Format: uuid */
                event_id: string;
                health?: components["schemas"]["AssetHealth"];
                /** Format: uuid */
                session_id: string;
                target: string;
            };
        };
        /** @description A failed run reruns from failure up to `retries` times, each `retry_delay_seconds` after the last ended. */
        OnFailure: {
            /** Format: int32 */
            retries: number;
            /** Format: int32 */
            retry_delay_seconds: number;
        };
        /** @description What a run process printed in one batch window, a segment per node and stream in the order printed. */
        OutputBatch: {
            /**
             * Format: int64
             * @description The run process's batch number within its claim, from 0; a retried batch is stored once.
             */
            batch: number;
            segments: components["schemas"]["OutputSegment"][];
        };
        /** @description Whether the server stored a batch; a retry of a stored batch is not stored again. */
        OutputBatchReceipt: {
            stored: boolean;
        };
        /**
         * @description How a printed line reads: as an error or as a warning.
         * @enum {string}
         */
        OutputLevel: "error" | "warning";
        /** @description One stored line; lines a size cap left out just before it are counted on it. */
        OutputLine: {
            /**
             * Format: date-time
             * @description When the server received the batch holding the line, within a few seconds of its printing.
             */
            at: string;
            level?: null | components["schemas"]["OutputLevel"];
            /** @description The node that printed it, or `run`. */
            node_key: string;
            /** Format: int64 */
            number: number;
            /** Format: int64 */
            omitted_before?: number;
            stream: components["schemas"]["OutputStream"];
            text: string;
        };
        /** @description A line that looks like an error, such as a traceback, or a warning; each stream keeps at most 10,000. */
        OutputMark: {
            level: components["schemas"]["OutputLevel"];
            /**
             * Format: int64
             * @description The line in the node's numbering.
             */
            line: number;
            stream: components["schemas"]["OutputStream"];
            /** @description The line's text, at most 300 bytes. */
            text: string;
        };
        /** @description How many lines matched in the part counted, and `from` for counting on; `None` once the count reached the output's end. */
        OutputMatches: {
            /** Format: int64 */
            continue_from?: number | null;
            /** Format: int64 */
            count: number;
        };
        /** @description Rows covering lines `from` up to `to`, and where the pages before and after start. */
        OutputPage: {
            /**
             * Format: int64
             * @description The first line the rows cover.
             */
            from: number;
            /**
             * Format: int64
             * @description The highest line number of the node, or of the run.
             */
            line_count: number;
            /**
             * Format: int64
             * @description `from` for the next page, when there are later lines.
             */
            next?: number | null;
            /**
             * Format: int64
             * @description `before` for the previous page, when there are earlier lines.
             */
            previous?: number | null;
            rows: components["schemas"]["OutputRow"][];
            /**
             * Format: int64
             * @description The line after the last the rows cover.
             */
            to: number;
        };
        /** @description A line, or a run of lines that are the same but for their numbers, folded into one row. */
        OutputRow: {
            /** @enum {string} */
            kind: "line";
            line: components["schemas"]["OutputLine"];
        } | {
            /** Format: int64 */
            count: number;
            /** Format: int64 */
            from: number;
            /** @enum {string} */
            kind: "similar";
            sample: components["schemas"]["OutputLine"];
        };
        /** @description The next match; across the whole output, how many match and which this is, when the output was small enough to scan; or where to continue. */
        OutputSearch: {
            /**
             * Format: int64
             * @description `from` for the next search in the same direction, when this one stopped before finding a match.
             */
            continue_from?: number | null;
            /** Format: int64 */
            count?: number | null;
            /** Format: int64 */
            line?: number | null;
            /** Format: int64 */
            rank?: number | null;
        };
        /** @description Complete lines one node printed to one stream, each ending in a newline. */
        OutputSegment: {
            /**
             * Format: int64
             * @description Bytes the run process dropped just before these lines because it could not send them fast enough.
             */
            dropped_bytes?: number;
            /** @description The node that printed the lines, keyed `<kind>:<name>`; `None` for lines printed outside a node. */
            node_key?: string | null;
            /**
             * Format: date-time
             * @description When the run process read these lines from the command's output, to the millisecond.
             */
            read_at: string;
            stream: components["schemas"]["OutputStream"];
            text: string;
        };
        /**
         * @description One process stream.
         * @enum {string}
         */
        OutputStream: "stdout" | "stderr";
        /** @description A running schedule whose next tick is more than 30 seconds late. */
        OverdueTick: {
            /** Format: uuid */
            location_id: string;
            location_name: string;
            name: string;
            /** Format: date-time */
            scheduled_for: string;
            target: string;
            /** @description Always `needs_attention`. */
            tier: components["schemas"]["ProblemTier"];
            /** Format: uuid */
            trigger_id: string;
        };
        /**
         * @description What a schedule tick or sensor request does while a run of the same job is active; people's requests always queue.
         * @enum {string}
         */
        Overlap: "queue" | "skip";
        PasswordChangeRequest: {
            current_password: string;
            new_password: string;
        };
        PasswordLoginRequest: {
            password: string;
            username: string;
        };
        /** @description A person to add who signs in with a password: their sign-in name, first password and built-in role everywhere, if any. */
        PasswordPersonRequest: {
            name: string;
            password: string;
            role?: null | components["schemas"]["BuiltinRole"];
        };
        PasswordSessionResponse: {
            csrf_token: string;
            identity: components["schemas"]["SessionIdentity"];
        };
        /** @description The past runs read, each by the ID as given, or why one can't be: too short, unknown or ambiguous. */
        PastRunsRead_Value: {
            error?: string | null;
            /** @description Each run by the ID as given; empty when `error` is set. */
            runs: {
                [key: string]: unknown;
            };
        };
        /** @description The events a paused sensor hasn't handled: what it catches up on, or skips, when it's turned on. */
        PausedBacklog: {
            /** @description Counted up to 1,000. */
            events: number;
            /** @description Whether counting stopped before the newest event, at 1,000 events or a bounded scan, so there may be more; `events` can then be 0. */
            more: boolean;
        };
        /** @description What a person sees of a paused sensor: its backlog, when an operator paused it, and its `on_resume`. */
        PausedSensor: {
            backlog: components["schemas"]["PausedBacklog"];
            /** @description Whether the reader may choose to skip: they hold trigger.toggle and sensor.reset_cursor on every node of the target. */
            can_skip: boolean;
            on_resume?: null | components["schemas"]["SensorResume"];
            /**
             * Format: date-time
             * @description When an operator paused it; `None` when its code pauses it.
             */
            paused_at?: string | null;
        };
        /** @description What a person may do, for display only: every request still checks its own authorization. */
        PersonAccess: {
            /** @description The actions the person holds outside any one location. */
            actions: components["schemas"]["Action"][];
            /** @description The current targets the person may view, ordered by location name, then target. */
            locations: components["schemas"]["LocationAccess"][];
            name: string;
            /** Format: uuid */
            principal_id: string;
        };
        /** @description The person just added. */
        PersonCreated: {
            /** Format: uuid */
            principal_id: string;
        };
        /** @description A target's health as people read it: its state, computed only here, and the newest observations it was computed from. */
        PersonLocationHealth_AssetLocationState_ProblemFact_NoExtra_AssetReport_NoExtra: Record<string, never> & {
            failed_deploy?: null | components["schemas"]["FailedDeploy_NoExtra"];
            /** @description Newest first, with this server's job concurrency cap warning on the current snapshot. */
            observations: components["schemas"]["Observation_AssetReport"][];
            release_refusal?: null | components["schemas"]["ReleaseRefusal"];
            /**
             * @description An asset target's state: its location worker, if it ever had one, still checks in or has gone quiet.
             * @enum {string}
             */
            state: "healthy" | "not_checking_in";
            /** @description The target's health as every page shows it: its worst open fact, and whether it stops runs. */
            verdict: components["schemas"]["LocationVerdict_ProblemFact"];
        };
        /** @description A stored platform event a person may see; the location target is absent for server-wide events. */
        PersonPlatformEvent: {
            event: components["schemas"]["PlatformEvent"];
            /** Format: uuid */
            event_id: string;
            /** Format: uuid */
            location_id?: string | null;
            /** Format: date-time */
            occurred_at: string;
            /** Format: int64 */
            storage_id: number;
            target?: string | null;
        };
        /** @description One scan of stored platform events, keeping those the person may see. */
        PersonPlatformEventPage: {
            /**
             * Format: int64
             * @description The `before` that continues the scan, absent once no older events remain; a page can be empty and still continue.
             */
            before?: number | null;
            events: components["schemas"]["PersonPlatformEvent"][];
            /** @description Stored events of this scan that this server can't read, such as a kind or shape from another release; each is listed, never dropped. */
            unreadable?: components["schemas"]["UnreadablePlatformEvent"][];
        };
        /** @description A person's UI preferences; one they never set holds its default. */
        PersonPreferences: {
            /** @description Whether job graphs draw their jobs by folder; off by default. */
            job_graph_folders: boolean;
        };
        /** @description A role assigned to one person, everywhere or on one location and target. */
        PersonRole: {
            /** Format: uuid */
            assignment_id: string;
            /** Format: uuid */
            location_id?: string | null;
            name: string;
            /** Format: uuid */
            principal_id: string;
            role_key: string;
            target?: string | null;
        };
        /** @description The event position a condition reads from, and a polling sensor's own value after secret redaction; the value needs view.evidence. */
        PersonSensorCursor: {
            custom?: string | null;
            /** Format: int64 */
            event_storage_id: number;
        };
        PersonSensorEvaluation: {
            abandoned_because?: null | components["schemas"]["AbandonReason"];
            cursor_after?: null | components["schemas"]["PersonSensorCursor"];
            cursor_before: components["schemas"]["PersonSensorCursor"];
            definition_fingerprint: string;
            /** @description The traceback or refusal of a failed tick, redacted; needs view.evidence. */
            error?: string | null;
            /** Format: uuid */
            evaluation_id: string;
            /** @description The event the function was called with; absent for a polling sensor. */
            event_id?: string | null;
            event_summary?: string | null;
            /** @description The failure code of a failed tick. */
            failure_code?: string | null;
            /** Format: date-time */
            finished_at?: string | null;
            /** @description What the function did: `handled`, `skipped`, `started`, `failed`, `timed_out`, `abandoned`, or `running` while in flight. */
            outcome: string;
            /** @description The latest phase: `requested` alone means the tick is in flight; otherwise `completed`, `failed`, `timed_out` or `abandoned`. */
            phase: string;
            /** Format: date-time */
            requested_at: string;
            /** @description The runs the tick started. */
            run_ids: string[];
            /** @description Why the function skipped, redacted; needs view.evidence. */
            skip_reason?: string | null;
            /** @description The operator who skipped the tick's event, so the function wasn't called. */
            skipped_by?: string | null;
            /** @description For each requested run the job's `skip` overlap dropped, the run that was active. */
            skipped_for: string[];
            /** @description Why the tick's details are missing: an earlier release recorded them in a form this one can't read. */
            unreadable?: string | null;
        };
        /** @description A run key is redacted and withheld like the custom cursor it usually derives from: empty without view.evidence. */
        PersonSensorRunRequest: {
            /** Format: uuid */
            evaluation_id: string;
            /** Format: date-time */
            queued_at: string;
            /** Format: uuid */
            run_id: string;
            run_key: string;
            status: components["schemas"]["RunStatus"];
        };
        /** @description A sensor's committed position and recent checks, for a person who may list the target. */
        PersonSensorState: {
            cursor?: null | components["schemas"]["PersonSensorCursor"];
            /** @description Fingerprint of the published definition; a check with another one ran older code. */
            definition_fingerprint: string;
            /** @description Newest first. */
            evaluations: components["schemas"]["PersonSensorEvaluation"][];
            failing?: null | components["schemas"]["SensorFailing"];
            paused?: null | components["schemas"]["PausedSensor"];
            /** @description Runs the sensor requested, by run key, newest first. */
            run_requests: components["schemas"]["PersonSensorRunRequest"][];
        };
        /** @description A person as administrators see them: how they sign in, their SSO groups and live sessions. */
        PersonSummary: {
            /**
             * Format: int64
             * @description Unrevoked, unexpired browser and CLI sessions; none while the person is disabled.
             */
            active_sessions: number;
            /** Format: date-time */
            created_at: string;
            /** Format: date-time */
            disabled_at?: string | null;
            /** @description Groups the identity provider reported at the person's last SSO sign-in. */
            groups: string[];
            has_password: boolean;
            /** Format: date-time */
            last_signed_in_at?: string | null;
            name: string;
            /** Format: uuid */
            principal_id: string;
        };
        /** @description One operator change of a trigger, as a person reads it: what changed, who changed it, when and why. */
        PersonTriggerChange: {
            /** @description The audited actor, such as `principal:<id>` for a person. */
            actor: string;
            /** @description The person's name when the actor is a person who still exists. */
            actor_name?: string | null;
            change: components["schemas"]["TriggerChange"];
            /**
             * Format: uuid
             * @description The change's own ID, as recorded in the security audit.
             */
            event_id: string;
            /** Format: date-time */
            occurred_at: string;
            /** @description The operator's reason, with credential-shaped text redacted. */
            reason: string;
            /**
             * Format: uuid
             * @description The publication that was current when the change was made.
             */
            snapshot_id: string;
        };
        /** @description A trigger as people list it, with its newest tick so a list needs no read per trigger. */
        PersonTriggerRecord_AssetDocument: components["schemas"]["TriggerRecord_AssetDocument"] & {
            declaration?: null | components["schemas"]["DeclarationSource"];
            latest_sensor_tick?: null | components["schemas"]["PersonSensorEvaluation"];
            latest_tick?: null | components["schemas"]["TickRecord"];
            sensor_failing?: null | components["schemas"]["SensorFailing"];
            /** @description A running schedule's next due times from `next_due_at` on, at most five; empty otherwise. */
            upcoming: string[];
        };
        /** @description A person asks a location for one named read-only operation, such as a connection test. */
        PersonWorkRequest: {
            reason: string;
            /** Format: uuid */
            request_id: string;
        };
        PlatformEvent: {
            /** @enum {string} */
            kind: "heartbeat";
            /**
             * Format: uuid
             * @description This server's ID, which it also holds the scheduler lease under.
             */
            replica_id: string;
            /** @description Whether this server runs a scheduler; absent from servers that predate it. */
            scheduler?: boolean | null;
            /**
             * Format: int64
             * @description The control store's database size on disk when the replica checked in.
             */
            store_bytes: number;
            /** @description The server's software version; absent from servers that predate it. */
            version?: string | null;
        } | {
            /** @enum {string} */
            kind: "scheduler_no_leader";
        } | {
            /** @enum {string} */
            kind: "tick_overdue";
            /** Format: date-time */
            scheduled_for: string;
            /** Format: uuid */
            trigger_id: string;
        } | {
            /** Format: date-time */
            horizon_end?: string | null;
            /** @enum {string} */
            kind: "calendar_horizon_low";
            /** Format: date-time */
            refresh_at: string;
            /** Format: uuid */
            trigger_id: string;
        } | {
            /** @enum {string} */
            kind: "location_broken";
            /** Format: date-time */
            last_seen_at: string;
            /** Format: uuid */
            location_id: string;
            target: string;
        } | {
            error?: string | null;
            /** Format: date-time */
            failed_at: string;
            /** @enum {string} */
            kind: "location_failing";
            /** Format: uuid */
            location_id: string;
            /** Format: int64 */
            serving_generation?: number | null;
            state: components["schemas"]["Value"];
            target: string;
        } | {
            /** Format: uuid */
            claim_id: string;
            code: string;
            /** @enum {string} */
            kind: "launch_failed";
            /** Format: uuid */
            run_id: string;
        } | (components["schemas"]["Value"] & {
            /** @enum {string} */
            kind: "run_failed";
        }) | (components["schemas"]["Value"] & {
            /** @enum {string} */
            kind: "run_blocked";
        }) | {
            /** @enum {string} */
            kind: "trigger_skipped";
            reason: string;
            /** Format: uuid */
            snapshot_id: string;
            /** Format: uuid */
            trigger_id: string;
        } | {
            /** Format: uuid */
            evaluation_id: string;
            /** @enum {string} */
            kind: "sensor_rechecked";
            /** Format: uuid */
            snapshot_id: string;
            /** Format: uuid */
            trigger_id: string;
        } | {
            /** @enum {string} */
            kind: "calendar_times_dropped";
            /** Format: uuid */
            snapshot_id: string;
            times: string[];
            /** Format: uuid */
            trigger_id: string;
        } | {
            /** Format: uuid */
            event_id: string;
            /** @description The stored type, such as `platform_run_failed`. */
            event_type: string;
            /** @enum {string} */
            kind: "unreadable_event_skipped";
            /**
             * Format: uuid
             * @description The location target the event concerns, when it names or leads to one.
             */
            location_id?: string | null;
            /** @description Why the event couldn't be read. */
            reason: string;
            /** Format: int64 */
            storage_id: number;
            target?: string | null;
        } | {
            /** Format: date-time */
            cut_at: string;
            error: string;
            /** @description The transaction sat idle past its limit, rather than a statement running past its own. */
            idle: boolean;
            /** @enum {string} */
            kind: "control_session_cut_off";
        } | {
            /** Format: date-time */
            ended_at: string;
            job_key?: string | null;
            /** @enum {string} */
            kind: "recall_run_lost";
            /** Format: uuid */
            location_id: string;
            /** Format: uuid */
            run_id: string;
            target: string;
        } | {
            /** @enum {string} */
            kind: "recall_prune_soon";
            /** Format: uuid */
            location_id: string;
            /**
             * Format: int64
             * @description Run invocations the store lacked when a pass last counted them.
             */
            missing?: number | null;
            /** Format: date-time */
            oldest_missing_at: string;
            /** Format: date-time */
            prunes_at: string;
            target: string;
        } | {
            /**
             * Format: uuid
             * @description Stored events written before the rename say `group_run_id`, which still reads.
             */
            job_group_run_id: string;
            job_key: string;
            /** @enum {string} */
            kind: "version_skipped";
            /** Format: uuid */
            location_id: string;
            /** @description The reason as one plain sentence, such as `makes marts_job also write udf:order_bonus`. */
            message: string;
            /** @description Why: `group_removed`, `member_removed`, `selection_removed`, `writes_more`, `rewrites_history`, `database_file_changed` or `unreadable`. */
            reason_code: string;
            /**
             * Format: uuid
             * @description The member's run that first passed over the version.
             */
            run_id: string;
            /**
             * Format: int64
             * @description The version passed over, and the version the member started on.
             */
            skipped_generation: number;
            /** Format: int64 */
            started_generation: number;
            target: string;
        };
        /** @description Problems derived from live state when read; nothing here is stored. */
        PlatformProblems_AssetLocationState_NoExtra: Record<string, never> & {
            broken_locations: components["schemas"]["BrokenLocation"][];
            /** @description Renewal progress for visible running calendars, including healthy ones. */
            calendar_renewals?: components["schemas"]["CalendarProgress"][];
            /** @description Calendars whose pending times a republish dropped, until their next successful tick. */
            dropped_calendar_times?: components["schemas"]["DroppedCalendarTimes"][];
            /** @description This server's event webhooks that can't deliver, until one delivers again. */
            failing_forwarding?: components["schemas"]["FailingForwarding"][];
            /** @description Checking-in locations whose latest report says they are failing. */
            failing_locations?: components["schemas"]["FailingLocation_AssetLocationState"][];
            /** @description Running calendar schedules whose dates run out within a day. */
            low_calendars?: components["schemas"]["LowCalendar"][];
            overdue_ticks: components["schemas"]["OverdueTick"][];
            /** @description Sensors checked again from scratch because their last check can't be read, until a check completes. */
            rechecked_sensors?: components["schemas"]["RecheckedSensor"][];
            scheduler_leader: boolean;
            /**
             * Format: int64
             * @description How many times a server has taken the lease; absent until a server first leads.
             */
            scheduler_lease_epoch?: number | null;
            /**
             * Format: date-time
             * @description When the last scheduler lease ran out, or will run out; absent until a server first leads.
             */
            scheduler_lease_expires_at?: string | null;
            /**
             * Format: uuid
             * @description The server that holds, or last held, the scheduler lease; absent until a server first leads.
             */
            scheduler_lease_holder?: string | null;
            /** @description Servers that checked in within the last few minutes, newest first. */
            servers?: components["schemas"]["ServerCheckIn"][];
            /** @description Stored events webhook delivery or a platform sensor skipped because this server can't read them, while they are kept and still can't be read. */
            skipped_events?: components["schemas"]["SkippedEvent"][];
            /** @description Triggers skipped because their stored job or pinned snapshot can't be read, until their location publishes again. */
            skipped_triggers?: components["schemas"]["SkippedTrigger"][];
        };
        /** @description A new value for one preference. */
        PreferenceUpdate: {
            value: boolean;
        };
        /**
         * @description A principal signs in as a person, or calls with an API key as a service account.
         * @enum {string}
         */
        PrincipalKind: "person" | "service";
        /**
         * @description The open facts the server detects about a target, worst first; a host's own facts take these in the same order.
         * @enum {string}
         */
        ProblemFact: "not_checking_in" | "work_refused" | "schedule_overdue" | "trigger_skipped" | "calendar_low" | "calendar_times_dropped" | "sensor_rechecked" | "event_skipped" | "healthy";
        /**
         * @description How serious a location's open problem is: whether its runs can happen at all.
         * @enum {string}
         */
        ProblemTier: "stops_runs" | "needs_attention";
        /** @description Code that injects a provider: a node (keyed `kind:name`), an `event_exporter` or a `sink`. */
        ProviderConsumer: {
            kind: string;
            name: string;
        };
        /** @description A provider as its location published it, from the class alone: never a setting value. */
        ProviderRecord: {
            /** @description The class as `module.qualname`. */
            class: string;
            /** @description The class docstring. */
            description: string;
            /** @description Each of those jobs with the provider's nodes it selects, in node order. */
            job_nodes?: {
                [key: string]: string[];
            };
            /** @description Jobs whose selection includes one of those nodes. */
            jobs?: string[];
            name: string;
            /** @description Snapshot nodes that run that code. */
            nodes?: string[];
            /** @description The file declaring the class, relative to the project. */
            path: string;
            settings: components["schemas"]["ProviderSetting"][];
            /** @description Code that injects the provider, in discovery order. */
            used_by: components["schemas"]["ProviderConsumer"][];
        };
        /** @description One declared setting field; its value stays in the location's environment. */
        ProviderSetting: {
            description?: string | null;
            /** @description The environment variable the setting is read from. */
            env: string;
            /** @description Whether this required secret is unset in the location's environment. */
            missing?: boolean;
            name: string;
            required: boolean;
            /** @description Whether the annotation is a pydantic secret type. */
            secret: boolean;
            /** @description The annotation as written, such as `str` or `SecretStr | None`. */
            type: string;
        };
        /** @description Providers the current snapshot declares; empty before a publish or when the project has none. */
        ProvidersRead: {
            providers: components["schemas"]["ProviderRecord"][];
            /** Format: uuid */
            snapshot_id?: string | null;
        };
        /** @description The newest three retained versions of a snapshot and the version serving the target, if any. */
        PublicationGroup: {
            name: string;
            recent: components["schemas"]["PublicationSummary"][];
            /** Format: int64 */
            retained: number;
            /** Format: int64 */
            serving_generation?: number | null;
        };
        /** @description A checkout version within its name, or a folder snapshot's generation. */
        PublicationSummary: {
            /** Format: int64 */
            generation: number;
            git_author?: string | null;
            git_dirty: boolean;
            git_revision?: string | null;
            /** Format: date-time */
            published_at: string;
            published_by?: string | null;
            serving: boolean;
            /** Format: uuid */
            snapshot_id: string;
            snapshot_name?: string | null;
            /** Format: int64 */
            target_generation?: number | null;
            /** Format: int64 */
            upload_bytes?: number | null;
            version: string;
        };
        /** @description A changed subject, such as `asset:orders`, or `role:analyst` (`role:` for those who can't assign roles). */
        PublishedChange: {
            change_kind: string;
            /** @description A changed node's columns added, removed or retyped since the previous publication, as its definition lists them. */
            columns?: components["schemas"]["ColumnChange"][];
            /** @description A changed node whose source text is the same and whose compiled SQL differs, as through a macro or variable. */
            compiled_only?: boolean;
            /** @description What changed in a changed node's own source or config, such as `Python and config changed`; absent when neither did. */
            detail?: string | null;
            subject_key: string;
        };
        /** @description One publication as people browse it: its commit, environment and changed definitions. */
        PublishedSnapshot_AssetDocument: {
            /** @description Added, changed and removed nodes and roles, in publication order. */
            changes: components["schemas"]["PublishedChange"][];
            /** @description A JSON document an asset project declared, shown as it was published. */
            connection?: Record<string, never>;
            /** @description Digest of the lock file and the Python and host versions; a change means dependencies changed. */
            environment_hash: string;
            /** Format: int64 */
            generation: number;
            git_author?: string | null;
            git_dirty: boolean;
            git_revision?: string | null;
            /** Format: date-time */
            published_at: string;
            /** Format: uuid */
            snapshot_id: string;
            /** @description The version of the host that published it. */
            version: string;
        };
        /** @description Why the scheduler cannot claim a queued run yet. Runs outside the listed location and target are counted, never named. */
        QueueWait: {
            /** @enum {string} */
            kind: "group_parent";
            /** Format: uuid */
            run_id: string;
        } | {
            /**
             * Format: int32
             * @description The upstream job's attempt when the group is retrying it; absent for its first attempt.
             */
            attempt?: number | null;
            job_key: string;
            /** @enum {string} */
            kind: "upstream_job";
            /** Format: uuid */
            run_id: string;
        } | {
            /** @enum {string} */
            kind: "job_running";
            /** Format: uuid */
            run_id: string;
        } | {
            holders: string[];
            job_concurrency_limit: string;
            /** @enum {string} */
            kind: "job_concurrency_limit_full";
        } | {
            job_concurrency_limit: string;
            /** @enum {string} */
            kind: "earlier_run";
            /** Format: uuid */
            run_id?: string | null;
        } | {
            file: string;
            holders: string[];
            /** @enum {string} */
            kind: "database_file";
        } | {
            file: string;
            /** @enum {string} */
            kind: "earlier_file_run";
            /** Format: uuid */
            run_id?: string | null;
        } | {
            /** Format: int32 */
            attempt: number;
            /** Format: date-time */
            due_at: string;
            /** @enum {string} */
            kind: "retry_delay";
        } | {
            /** Format: date-time */
            due_at: string;
            /** @enum {string} */
            kind: "not_before";
            time: string;
            timezone: string;
        };
        /** @description A sensor whose last check, recorded by an earlier release, can't be read, so it is checked again from scratch; it clears once a check completes. */
        RecheckedSensor: {
            /** Format: uuid */
            location_id: string;
            location_name: string;
            name: string;
            /** Format: date-time */
            rechecked_at: string;
            target: string;
            /** @description Always `needs_attention`. */
            tier: components["schemas"]["ProblemTier"];
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description The server's newest refusal of a location that runs another release than the server. */
        ReleaseRefusal: {
            /** @description The refusal the location received, naming both releases. */
            reason: string;
            /** Format: date-time */
            refused_at: string;
        };
        /**
         * @description Where a republish request stands.
         * @enum {string}
         */
        RepublishState: "pending" | "published" | "failed" | "expired";
        /** @description A republish request and its result once the location has one. */
        RepublishStatus: {
            /** Format: date-time */
            completed_at?: string | null;
            error?: string | null;
            /** Format: date-time */
            expires_at: string;
            /** Format: int64 */
            generation?: number | null;
            /** Format: uuid */
            location_id: string;
            progress?: null | components["schemas"]["WorkProgress"];
            reason: string;
            /** Format: uuid */
            request_id: string;
            /** Format: date-time */
            requested_at: string;
            requested_by: string;
            /** Format: uuid */
            snapshot_id?: string | null;
            state: components["schemas"]["RepublishState"];
            target: string;
        };
        /** @description A retry derives its execution scope from a terminal run, never from caller selectors. */
        RerunRequest: {
            from_failure: boolean;
            /** @description Rerun only these nodes of the source run; each must be in its selection. */
            nodes?: string[];
            /** Format: int64 */
            priority: number;
            reason: string;
            /**
             * Format: uuid
             * @description A new random (UUID v4) or time-ordered (UUID v7) ID; name-based (v5) IDs are refused as the server derives those.
             */
            run_id: string;
            /** Format: uuid */
            source_run_id: string;
        };
        /** @description The most of a job's nodes a run of it builds at once on its target. */
        ResolvedConcurrency: {
            /** Format: int64 */
            limit: number;
        };
        /** @description A person's retry of a member job inside its group run, which is still going: the member's next attempt there. */
        RetryMemberRequest: {
            /** Format: uuid */
            job_group_run_id: string;
            job_key: string;
            reason: string;
            /**
             * Format: uuid
             * @description A new random (UUID v4) or time-ordered (UUID v7) ID; name-based (v5) IDs are refused as the server derives those.
             */
            run_id: string;
            scope: components["schemas"]["RetryMemberScope"];
        };
        /**
         * @description What a person's member retry builds again.
         * @enum {string}
         */
        RetryMemberScope: "unfinished_nodes" | "whole_job";
        /** @description The exact extra work a person saw before confirming a member retry. */
        RetryPlan: {
            /** Format: int64 */
            generation: number;
            rebuild: string[];
            selections: {
                [key: string]: string[];
            };
            /** Format: uuid */
            snapshot_id: string;
        };
        /** @description The evidence available without starting a worker. */
        ReuseEstimate: {
            outcome: string;
            reason: string;
            /** Format: uuid */
            source_run_id?: string | null;
            unknown_until_run: string[];
        };
        RoleAssignmentRequest: {
            /** Format: uuid */
            location_id?: string | null;
            /** Format: uuid */
            principal_id: string;
            revoke?: boolean;
            role: components["schemas"]["RoleKey"];
            target?: string | null;
        };
        /** @description Who holds which role where: assigned to people here, or mapped to SSO groups in server config. */
        RoleHoldings: {
            assignments: components["schemas"]["PersonRole"][];
            group_roles: components["schemas"]["GroupRole"][];
        };
        /** @description A built-in role by name, or a custom role a location publishes. */
        RoleKey: components["schemas"]["BuiltinRole"] | string;
        /** @description A role usable on one location target: built in, or published by the location's project. */
        RoleOverview_RoleOverviewGrant_Action: {
            builtin: boolean;
            /** @description The project's description; absent for built-in roles. */
            description?: string | null;
            /** @description Built-in roles: one grant without selectors, meaning every node. Custom roles: their published grants. */
            grants: {
                matched: {
                    [key: string]: string[];
                };
                nodes: string[];
                permissions: ("view" | "view.evidence" | "job.run" | "run.cancel" | "run.rerun" | "run.rewrite_history" | "run.prioritise" | "run.vars" | "run.janitor" | "trigger.toggle" | "sensor.reset_cursor" | "run.adhoc" | "location.republish" | "snapshot.publish" | "sandbox_worker.connect" | "user.manage" | "role.assign" | "audit.view")[];
            }[];
            /**
             * Format: int64
             * @description Active people holding the role here or everywhere, assigned directly or through an SSO group.
             */
            holders: number;
            key: string;
        };
        /** @description A run whose latest acknowledgement event marks it handled. */
        RunAcknowledgement: {
            /** Format: date-time */
            acknowledged_at: string;
            /** @description The person's name, or the audit actor when the person no longer exists. */
            acknowledged_by: string;
            /** Format: uuid */
            run_id: string;
        };
        /** @description One lineage edge between two nodes of a run: `from` is a node that `to` reads, in the snapshot the run was pinned to. */
        RunEdgeRecord: {
            from: string;
            to: string;
        };
        /** @enum {string} */
        RunKind: "job" | "job_group" | "adhoc";
        /** @description A listing of runs: those it read, and a marker for each row in the same window it couldn't read. */
        RunListing_AssetRunRecord: {
            /** @description Newest first, or the queue in claim order. */
            runs: {
                cancel_forced?: boolean;
                cancel_reason?: string | null;
                /** Format: date-time */
                cancel_requested_at?: string | null;
                cancelled_by?: string | null;
                canceller_name?: string | null;
                /** Format: date-time */
                ended_at?: string | null;
                git_branch?: string | null;
                git_dirty?: boolean | null;
                git_revision?: string | null;
                job_key?: string | null;
                kind: components["schemas"]["RunKind"];
                /** Format: int64 */
                last_event_storage_id: number;
                /** Format: date-time */
                last_heartbeat_at?: string | null;
                /** Format: date-time */
                launched_at?: string | null;
                /** Format: uuid */
                location_id: string;
                /**
                 * Format: int64
                 * @description The generation of that name the run builds.
                 */
                name_generation?: number | null;
                node_counts_json: {
                    [key: string]: number;
                };
                not_waited_for?: components["schemas"]["NotWaitedFor"][];
                origin: components["schemas"]["RunOrigin"];
                /** Format: uuid */
                parent_run_id?: string | null;
                /** Format: int64 */
                priority: number;
                queue?: null | components["schemas"]["RunQueueState"];
                /** Format: date-time */
                queued_at: string;
                /**
                 * Format: int64
                 * @description The generation of that name the run was queued on, when it started on a newer one.
                 */
                queued_generation?: number | null;
                reason_code?: null | components["schemas"]["RunReasonCode"];
                requested_by: string;
                requester_name?: string | null;
                /** Format: uuid */
                rerun_of_run_id?: string | null;
                /** Format: uuid */
                root_run_id: string;
                /** Format: uuid */
                run_id: string;
                run_process_stop?: null | components["schemas"]["RunProcessStop"];
                /** @description The nodes the run selected when it was queued. */
                selection?: string[];
                skipped_versions?: components["schemas"]["SkippedVersion"][];
                /** Format: int64 */
                snapshot_generation?: number | null;
                /** Format: uuid */
                snapshot_id: string;
                /** @description The name the run's snapshot was published under, such as `default` or a branch's name. */
                snapshot_name?: string | null;
                /** Format: date-time */
                started_at?: string | null;
                status: components["schemas"]["RunStatus"];
                status_reason?: string | null;
                /** Format: date-time */
                stopping_until?: string | null;
                target: string;
                /** Format: uuid */
                tick_id?: string | null;
                /** Format: uuid */
                trigger_id?: string | null;
                trigger_name?: string | null;
                waiting_for?: components["schemas"]["NodeWait"][];
            }[];
            /** @description Rows of the same window that couldn't be read, in the same order; together with `runs` they hold at most the listing's limit. */
            unreadable: components["schemas"]["UnreadableRun"][];
        };
        /** @description A run's and its member runs' nodes changed since a version, by run, oldest run first. */
        RunNodeChanges_AssetRunNodes: {
            /** @description Parent and member count on paged reads. Restart if this or `version` changes: retention can remove a member without a new event. */
            family_size?: number | null;
            /** @description Whether this is every node of every run, which replaces all the page holds. */
            full: boolean;
            /** @description Every run in a full answer; otherwise only the runs with changes. */
            runs: {
                /** @description Every node of the run, rather than only those changed since the version asked about. */
                full: boolean;
                nodes: components["schemas"]["AssetNodeRecord"][];
                /** Format: uuid */
                run_id: string;
            }[];
            /**
             * Format: int64
             * @description The version this answer brings the page to: the newest storage ID of an event that changed these runs' nodes. Pass it as `since` on the next read.
             */
            version: number;
        };
        /** @description One node of one run whose error to read. */
        RunNodeErrorKey: {
            node_key: string;
            /** Format: uuid */
            run_id: string;
        };
        /** @description One node's error read: its failure, its refusal, or neither when the node is not in that run. */
        RunNodeErrorRead: {
            /**
             * Format: uuid
             * @description The audited decision behind a refusal; null when allowed.
             */
            decision_id?: string | null;
            error?: null | components["schemas"]["RunNodeFailure"];
            node_key: string;
            /** @description Why the person may not read this node's error; null when they may. */
            refusal?: string | null;
            /** Format: uuid */
            run_id: string;
        };
        /** @description Up to 100 nodes whose errors to read, from any runs of the location target. */
        RunNodeErrorsRequest: {
            nodes: components["schemas"]["RunNodeErrorKey"][];
        };
        /** @description A failed node's error, as a person with view.evidence on it reads it. */
        RunNodeFailure: {
            error_code?: string | null;
            /** @description The node's output in the UI; null when the server has no origin. */
            logs_url?: string | null;
            /** @description Null when the run process reported none or the run's history has been pruned. */
            message?: string | null;
            node_key: string;
            /** @description Relative to the project root, with `/` separators; null when the run's snapshot is gone. */
            path?: string | null;
            /** @description Where the node failed, such as `staging`, `audit` or `post_hook`; null for other nodes or when not reported. */
            phase?: string | null;
            /** @description The node in the run's UI page; null when the server has no origin. */
            url?: string | null;
            /** @description What the node warned of while it ran; absent when there are none or the run's history has been pruned. */
            warnings?: string[];
        };
        /** @enum {string} */
        RunOrigin: "manual" | "schedule" | "sensor" | "rerun" | "backfill";
        /** @description What a run printed, per node, without its text; one node's error and warning lines; and what a size cap left out. */
        RunOutputIndex: {
            /**
             * Format: int64
             * @description Bytes the run process dropped because it could not send them fast enough.
             */
            dropped_bytes: number;
            /**
             * Format: int64
             * @description Lines the whole run printed, numbered in the order printed.
             */
            line_count: number;
            /** @description Lines the run's nodes logged with `ctx.log`, oldest first. */
            logs: components["schemas"]["NodeLogLine"][];
            /** @description The named node's lines that look like errors or warnings, by line; empty when no node is named. */
            marks: components["schemas"]["OutputMark"][];
            nodes: components["schemas"]["NodeOutputSummary"][];
            /**
             * Format: int64
             * @description Bytes and lines past `max_bytes_per_run` that were dropped between the run's first and last parts.
             */
            omitted_bytes: number;
            /** Format: int64 */
            omitted_lines: number;
        };
        /** @description Filtered runs with counts from before the tab filter and children from before any row filter. */
        RunPage_AssetRunRecord: {
            children: {
                [key: string]: number;
            };
            counts: components["schemas"]["RunTabCounts"];
            next_cursor?: string | null;
            runs: {
                cancel_forced?: boolean;
                cancel_reason?: string | null;
                /** Format: date-time */
                cancel_requested_at?: string | null;
                cancelled_by?: string | null;
                canceller_name?: string | null;
                /** Format: date-time */
                ended_at?: string | null;
                git_branch?: string | null;
                git_dirty?: boolean | null;
                git_revision?: string | null;
                job_key?: string | null;
                kind: components["schemas"]["RunKind"];
                /** Format: int64 */
                last_event_storage_id: number;
                /** Format: date-time */
                last_heartbeat_at?: string | null;
                /** Format: date-time */
                launched_at?: string | null;
                /** Format: uuid */
                location_id: string;
                /**
                 * Format: int64
                 * @description The generation of that name the run builds.
                 */
                name_generation?: number | null;
                node_counts_json: {
                    [key: string]: number;
                };
                not_waited_for?: components["schemas"]["NotWaitedFor"][];
                origin: components["schemas"]["RunOrigin"];
                /** Format: uuid */
                parent_run_id?: string | null;
                /** Format: int64 */
                priority: number;
                queue?: null | components["schemas"]["RunQueueState"];
                /** Format: date-time */
                queued_at: string;
                /**
                 * Format: int64
                 * @description The generation of that name the run was queued on, when it started on a newer one.
                 */
                queued_generation?: number | null;
                reason_code?: null | components["schemas"]["RunReasonCode"];
                requested_by: string;
                requester_name?: string | null;
                /** Format: uuid */
                rerun_of_run_id?: string | null;
                /** Format: uuid */
                root_run_id: string;
                /** Format: uuid */
                run_id: string;
                run_process_stop?: null | components["schemas"]["RunProcessStop"];
                /** @description The nodes the run selected when it was queued. */
                selection?: string[];
                skipped_versions?: components["schemas"]["SkippedVersion"][];
                /** Format: int64 */
                snapshot_generation?: number | null;
                /** Format: uuid */
                snapshot_id: string;
                /** @description The name the run's snapshot was published under, such as `default` or a branch's name. */
                snapshot_name?: string | null;
                /** Format: date-time */
                started_at?: string | null;
                status: components["schemas"]["RunStatus"];
                status_reason?: string | null;
                /** Format: date-time */
                stopping_until?: string | null;
                target: string;
                /** Format: uuid */
                tick_id?: string | null;
                /** Format: uuid */
                trigger_id?: string | null;
                trigger_name?: string | null;
                waiting_for?: components["schemas"]["NodeWait"][];
            }[];
            unreadable: components["schemas"]["UnreadableRun"][];
        };
        /** @description How the server stopped a run process: when it asked it to stop, the grace it gave, when it killed it, and the exit code it ended the run with. */
        RunProcessStop: {
            /**
             * Format: int64
             * @description The run process's exit code when the server ended the run after it exited; null when the run process reported the end itself.
             */
            exit_code?: number | null;
            /**
             * Format: int32
             * @description How long the server waits after SIGTERM before SIGKILL, at least; a Python step stopping can extend it up to the server's `max_cancel_grace`.
             */
            grace_seconds: number;
            /** Format: date-time */
            sigkill_at?: string | null;
            /**
             * Format: date-time
             * @description The newest SIGTERM; null when the server only killed the run process.
             */
            sigterm_at?: string | null;
        };
        /** @description A queued run's place in claim order within its location and target, and what holds it back. */
        RunQueueState: {
            /**
             * Format: int32
             * @description 1-based, in the order the scheduler claims: priority, then queue time.
             */
            position: number;
            /** @description Empty when nothing holds the run back and it starts on a free run process. */
            waits: components["schemas"]["QueueWait"][];
        };
        /**
         * @description Why a run ended without succeeding, from a closed set; a failed run always has one, except from a run process of a release before codes.
         * @enum {string}
         */
        RunReasonCode: "node_failed" | "command_failed" | "run_refused" | "run_process_start_failed" | "control_lost" | "reports_refused" | "run_process_lost" | "supervisor_stopped" | "launch_rejected" | "launch_failed" | "sandbox_worker_unavailable" | "snapshot_unreadable" | "run_record_unreadable" | "member_failed" | "upstream_not_succeeded" | "cancelled" | "release_mismatch" | "other";
        /** @enum {string} */
        RunStatus: "queued" | "launched" | "running" | "unresponsive" | "success" | "warn" | "failed" | "cancelled" | "skipped" | "blocked";
        RunTabCounts: {
            active: number;
            /**
             * Format: int64
             * @description The unfiltered queue view, capped at the same 1000 entries as the queue listing.
             */
            queue: number;
            queued: number;
        };
        Schedule: {
            expression: string;
            /** @enum {string} */
            kind: "cron";
            timezone: string;
        } | {
            /** @enum {string} */
            kind: "calendar";
            /** Format: date-time */
            refresh_at: string;
            times: string[];
        };
        /** @description Durable security facts with an exclusive storage-order cursor. */
        SecurityAuditEvent: {
            action: string;
            actor: string;
            actor_kind?: null | components["schemas"]["PrincipalKind"];
            /** @description The person's name when `actor` is a principal; person reads set it, exports leave it out. */
            actor_name?: string | null;
            after_json: unknown;
            before_json: unknown;
            /** Format: uuid */
            event_id: string;
            granting_role: string;
            ip_address?: string | null;
            /** Format: date-time */
            occurred_at: string;
            /** Format: uuid */
            request_id: string;
            scope_json: unknown;
            /** Format: int64 */
            storage_id: number;
        };
        /** @description The nodes a selection picks in the current publication, or why the host refuses the selectors. */
        SelectionEvaluation: {
            /**
             * Format: int64
             * @description How many of them are audits, for a host that has them.
             */
            audits?: number;
            /**
             * Format: int64
             * @description Every selected node and audit, across all pages.
             */
            count: number;
            error?: null | components["schemas"]["SelectionProblem"];
            /** @description One page of the selected `kind:name` keys, sorted. */
            keys: string[];
            /**
             * Format: int32
             * @description The offset of the next page, when there is one.
             */
            next_offset?: number | null;
            /**
             * Format: uuid
             * @description The publication evaluated; `None` before the first one.
             */
            snapshot_id?: string | null;
        };
        /** @enum {string} */
        SelectionField: "select" | "exclude";
        /** @description One selector token in the request's `select` or `exclude` text. */
        SelectionLocation: {
            /** Format: int32 */
            end: number;
            field: components["schemas"]["SelectionField"];
            /**
             * Format: int32
             * @description Where the token starts and ends in its field, in UTF-16 code units, as JavaScript indexes strings.
             */
            start: number;
            token: string;
        };
        /** @description Why the host refuses a selection, where, and what might have been meant. */
        SelectionProblem: {
            /** @description The selector error code, such as `S007`; `None` when the selection as a whole is refused. */
            code?: string | null;
            /** @description The host's own help line, such as "did you mean 'orders'?". */
            help?: string | null;
            location?: null | components["schemas"]["SelectionLocation"];
            message: string;
            refused?: null | components["schemas"]["SelectionRefusal"];
            /** @description Replacements for that whole token, closest first. */
            suggestions: string[];
        };
        /** @description One refused comma part: its exact text and position in the token, its selector type and value. */
        SelectionRefusal: {
            /**
             * Format: int32
             * @description Which comma part of the token it is, from 0.
             */
            index: number;
            /** @description The part as typed, such as `+tag:finanse`. */
            part: string;
            /** @description The selector type, such as `tag`, `name`, or a node type such as `asset`. */
            type: string;
            /** @description The value the part names, without its type prefix or `+` markers, such as `finanse`. */
            value: string;
        };
        /** @description One variable: what declares it, each value set for it, and how many nodes read it by name. */
        SelectionVariable: {
            /** @description The only values it takes, when its declaration lists them; withheld like a value. */
            allowed?: unknown[] | null;
            /** @description The project declares it; false for one only a target or job sets, or a node reads. */
            declared: boolean;
            description?: string | null;
            /** @description The jobs whose settings set it. */
            jobs: components["schemas"]["JobVariableValue"][];
            name: string;
            project_default?: unknown;
            /** @description Nodes that read it by name. */
            read_by: number;
            /** @description Its value on this target, which overrides the project's. */
            target_value?: unknown;
        };
        /** @description The project's variables on a target, as a plan offers them after `--vars`. */
        SelectionVariables: {
            /** @description Python nodes that may read any variable through `ctx.vars`. */
            any_readers: number;
            /**
             * Format: uuid
             * @description The publication described; `None` before the first one.
             */
            snapshot_id?: string | null;
            /** @description By name. */
            variables: components["schemas"]["SelectionVariable"][];
        };
        /** @description A paused sensor that a change would turn on with missed events and neither a `resume` nor an `on_resume` to say what to do with them. */
        SensorChoiceNeeded: {
            /** @description Counted up to 1,000. */
            events: number;
            /** @description Whether counting stopped early, so there may be more; `events` can then be 0. */
            more: boolean;
            name: string;
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description A sensor whose latest ticks failed: since when, and the event it is stuck on. */
        SensorFailing: {
            /** @description The event the failed ticks were called with; absent for a polling sensor. */
            event_id?: string | null;
            event_summary?: string | null;
            failed_ticks: number;
            /** @description Why the newest failing tick failed, when the function gave no error, as for a location that didn't answer. */
            reason?: string | null;
            /**
             * Format: date-time
             * @description When the first of the failed ticks since the last good one started.
             */
            since: string;
        };
        /**
         * @description What a sensor turned back on does with the events from while it was paused.
         * @enum {string}
         */
        SensorResume: "catch_up" | "skip";
        /** @description A server as its newest heartbeat describes it. */
        ServerCheckIn: {
            /** Format: date-time */
            last_seen_at: string;
            /** @description Whether it runs a scheduler; absent for servers that predate reporting it. */
            scheduler?: boolean | null;
            /**
             * Format: uuid
             * @description The ID it checks in and holds the scheduler lease under.
             */
            server_id: string;
            /** @description Its software version; absent for servers that predate reporting it. */
            version?: string | null;
        };
        /** @description How long the server keeps each kind of record; null where it keeps them until they are removed. */
        ServerRetention: {
            /** Format: int64 */
            audit_days?: number | null;
            /** Format: int64 */
            heartbeat_days?: number | null;
            /** Format: int64 */
            location_health_days?: number | null;
            /** Format: int64 */
            platform_alert_days?: number | null;
            /**
             * Format: int64
             * @description Days a finished run keeps its log of events, statements and output.
             */
            run_log_days?: number | null;
            /**
             * Format: int64
             * @description Finished runs per location target that keep their logs.
             */
            run_logs_kept?: number | null;
            /**
             * Format: int64
             * @description Days the control database keeps a finished run and its node statuses.
             */
            run_summary_days?: number | null;
            /**
             * Format: int64
             * @description Days the control database keeps the scheduler's events that name no kept run.
             */
            scheduler_event_days?: number | null;
            /** Format: int64 */
            sensor_evaluation_days?: number | null;
            /**
             * Format: int64
             * @description Publications kept per location target.
             */
            snapshots_kept?: number | null;
            /**
             * Format: int64
             * @description Builds of each node, and results of each check, the store mirrors from the warehouse.
             */
            state_history_versions?: number | null;
            /** Format: int64 */
            statistics_days?: number | null;
        };
        /** @description The server's version, storage, sign-in and retention, for administrators. */
        ServerSettings: {
            installation: components["schemas"]["InstallationRecord"];
            login_mode: components["schemas"]["LoginMode"];
            retention: components["schemas"]["ServerRetention"];
            /** @description Whether this server runs the scheduler; another server may hold the lease. */
            scheduler: boolean;
            version: string;
        };
        /** @description The server row of the health report. */
        ServerSummary: {
            /** Format: date-time */
            started_at: string;
            /** Format: int64 */
            uptime_seconds: number;
            version: string;
        };
        ServiceAccountRole: {
            role: components["schemas"]["BuiltinRole"];
        };
        ServiceAccountState: {
            disabled: boolean;
        };
        /** @description A service account as administrators see it: its role, state and working keys. */
        ServiceAccountSummary: {
            /** Format: date-time */
            created_at: string;
            created_by?: string | null;
            description?: string | null;
            /**
             * Format: date-time
             * @description While set, every key of the account is refused.
             */
            disabled_at?: string | null;
            /** @description Keys that work, or will once the account is enabled: the current key first, then one still in its overlap. */
            keys: components["schemas"]["ServiceKeySummary"][];
            /**
             * Format: date-time
             * @description The newest last use of any of its keys, stopped ones included.
             */
            last_used_at?: string | null;
            name: string;
            /** Format: uuid */
            principal_id: string;
            role?: null | components["schemas"]["BuiltinRole"];
        };
        /**
         * @description How a service account key came to be: issued by the server, or chosen by its owner and imported.
         * @enum {string}
         */
        ServiceKeyOrigin: "issued" | "imported";
        /** @description A rotation: how many minutes the replaced key keeps working, at most a day; none or 0 stops it at once. */
        ServiceKeyRotation: {
            /** Format: int64 */
            overlap_minutes?: number | null;
        };
        /** @description One working key of a service account; never the key itself. */
        ServiceKeySummary: {
            /** Format: date-time */
            created_at: string;
            /** @description Who made it; none when the control-store owner did, with the CLI. */
            created_by?: string | null;
            /**
             * Format: date-time
             * @description When a key replaced by a rotation stops working; none for the current key.
             */
            expires_at?: string | null;
            /** Format: uuid */
            key_id: string;
            /**
             * Format: date-time
             * @description The last request this key authenticated that wasn't refused.
             */
            last_used_at?: string | null;
            origin: components["schemas"]["ServiceKeyOrigin"];
            /** @description The non-secret start of the key. */
            prefix: string;
        };
        SessionIdentity: {
            /** Format: date-time */
            expires_at: string;
            /** Format: uuid */
            principal_id: string;
            /** Format: uuid */
            session_id: string;
        };
        /** @description A stored event webhook delivery or a platform sensor skipped because this server can't read it; it clears once the event can be read or is pruned. */
        SkippedEvent: {
            /** Format: uuid */
            event_id: string;
            /** @description The stored type, such as `platform_run_failed`. */
            event_type: string;
            /**
             * Format: uuid
             * @description The location target the event concerns; absent when it names none that can be read.
             */
            location_id?: string | null;
            location_name?: string | null;
            /** @description Why the event couldn't be read. */
            reason: string;
            /**
             * Format: date-time
             * @description When it was first skipped.
             */
            skipped_at: string;
            /** Format: int64 */
            storage_id: number;
            target?: string | null;
            /** @description Always `needs_attention`, by `LocationFact::problem_tier`. */
            tier: components["schemas"]["ProblemTier"];
        };
        /** @description Dismisses the problem of one stored event webhooks and sensors skipped because it can't be read; an event ID applies once. */
        SkippedEventDismissalRequest: {
            /** Format: uuid */
            event_id: string;
            /**
             * Format: int64
             * @description The skipped stored event's storage ID, as the problem lists it.
             */
            storage_id: number;
        };
        /** @description A trigger the scheduler skips because its stored job or pinned snapshot can't be read, or a sensor whose check failed; it clears once its location publishes again or, for a sensor, a later check completes. */
        SkippedTrigger: {
            /** Format: uuid */
            location_id: string;
            location_name: string;
            name: string;
            reason: string;
            /**
             * Format: date-time
             * @description When it was first skipped for this snapshot.
             */
            skipped_at: string;
            target: string;
            /** @description Always `needs_attention`. */
            tier: components["schemas"]["ProblemTier"];
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description A published version a member of a group run passed over as it started, because that version can't serve it; the member ran the newest version that could. */
        SkippedVersion: {
            /** Format: int64 */
            generation: number;
            /** @description The member job that passed over the version. */
            job_key?: string;
            /** @description The reason as one plain sentence, such as `removes support_job from the group`. */
            message: string;
            /** @description Why: `group_removed`, `member_removed`, `group_changed`, `selection_removed`, `access_denied`, `database_file_changed` or `unreadable`; runs recorded before access was checked again also show `writes_more` and `rewrites_history`. */
            reason_code: string;
        };
        /** @description The runnable version stays put when a newer checkout fails to compile. */
        SnapshotChoice: {
            branch?: string | null;
            commit?: string | null;
            dirty: boolean;
            environment_hash: string;
            /** Format: int64 */
            generation?: number | null;
            last_error?: string | null;
            name: string;
            /** Format: date-time */
            published_at: string;
            published_by?: string | null;
            /** Format: uuid */
            snapshot_id?: string | null;
        };
        SnapshotNames: {
            allow_named_snapshots: boolean;
            snapshots: components["schemas"]["SnapshotChoice"][];
        };
        /** @description Immutable publication metadata. Generations increase independently per location and target. */
        SnapshotRecord: {
            /** Format: int64 */
            generation: number;
            /** Format: uuid */
            location_id: string;
            manifest_digest: string;
            /** Format: date-time */
            published_at: string;
            /** Format: uuid */
            snapshot_id: string;
            target: string;
        };
        /** @description A group member's time of day: for `start_by`, when it starts whether or not the members it runs after have ended; for `not_before`, the earliest it starts; both in a group run a schedule or sensor started. */
        StartBy: {
            /** @description The time of day, as `HH:MM`. */
            time: string;
            /** @description The time zone the time is read in, such as `Europe/London`. */
            timezone: string;
        };
        StartedLogin: {
            browser_code: string;
            /** Format: date-time */
            expires_at: string;
        };
        /**
         * @description Where the control store keeps its data.
         * @enum {string}
         */
        StorageKind: "sqlite" | "postgresql";
        /** @enum {string} */
        TickOutcome: "requested" | "covered" | "skipped";
        TickRecord: {
            /** Format: uuid */
            active_run_id?: string | null;
            /** Format: uuid */
            covered_by_run_id?: string | null;
            /** Format: int64 */
            epoch: number;
            /** Format: date-time */
            evaluated_at: string;
            /**
             * Format: date-time
             * @description The first due time it covers before its own; null with `missed_count`.
             */
            first_missed_at?: string | null;
            /**
             * Format: date-time
             * @description The last due time it covers before its own; null with `missed_count`.
             */
            last_missed_at?: string | null;
            /**
             * Format: int64
             * @description After a gap with no scheduler, how many due times this tick covers, its own included (100,001 above 100,000); null when on time.
             */
            missed_count?: number | null;
            outcome: components["schemas"]["TickOutcome"];
            /** Format: uuid */
            run_id?: string | null;
            /** Format: date-time */
            scheduled_for: string;
            /** Format: uuid */
            tick_id: string;
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description Each change of a trigger batch, in order: applied, or already made by an earlier request with the same event ID. */
        TriggerBatchResponse: {
            applied: boolean[];
        };
        /** @description Operator changes are immutable facts; clearing an override restores the published code default. */
        TriggerChange: {
            /** @enum {string} */
            kind: "enable";
            resume?: null | components["schemas"]["SensorResume"];
        } | {
            /** @enum {string} */
            kind: "pause";
        } | {
            /** @enum {string} */
            kind: "reset_default";
            resume?: null | components["schemas"]["SensorResume"];
        } | {
            /** @enum {string} */
            kind: "set_cursor";
            /** Format: date-time */
            time: string;
        } | {
            /** @enum {string} */
            kind: "reset_cursor";
        } | {
            event: string;
            /** @enum {string} */
            kind: "skip_event";
        };
        /** @description Several trigger changes made together, all or nothing. */
        TriggerChangeBatch: {
            /** @description Only `enable`, `pause` and `reset_default`, each on its own trigger. */
            changes: components["schemas"]["TriggerChangeRequest"][];
        };
        TriggerChangeRecord: {
            /** Format: date-time */
            occurred_at: string;
            request_json: components["schemas"]["TriggerChangeRequest"];
            /** Format: uuid */
            snapshot_id: string;
        };
        TriggerChangeRequest: {
            actor: string;
            change: components["schemas"]["TriggerChange"];
            /** Format: uuid */
            event_id: string;
            reason: string;
            /** Format: uuid */
            trigger_id: string;
        };
        /** @description A trigger batch that changed nothing, because these sensors would turn on with missed events and neither a `resume` nor an `on_resume`. */
        TriggerChoiceNeededBody: {
            error: string;
            sensors: components["schemas"]["SensorChoiceNeeded"][];
        };
        TriggerDefinition: {
            declared_at?: null | components["schemas"]["DeclaredAt"];
            default_status?: components["schemas"]["TriggerStatus"];
            description: string;
            job_key: string;
            schedule: components["schemas"]["Schedule"];
            /** Format: date-time */
            starts_at?: string | null;
            /** @description The targets the declaration is limited to; empty for every target. */
            targets?: string[];
        };
        /** @description A published trigger and its state. */
        TriggerRecord_AssetDocument: {
            /** @description A JSON document an asset project declared, shown as it was published. */
            definition_json: Record<string, never>;
            /** @description The job or group a schedule starts; `None` for a sensor, whose function chooses. */
            job_key?: string | null;
            /** Format: date-time */
            last_tick_for?: string | null;
            name: string;
            /** Format: date-time */
            next_due_at?: string | null;
            status: components["schemas"]["TriggerStatus"];
            /** Format: uuid */
            trigger_id: string;
        };
        /** @enum {string} */
        TriggerStatus: "running" | "paused";
        /** @description A stored platform event this server can't read: what is known about it and why reading it failed. */
        UnreadablePlatformEvent: {
            /** @description Why the event couldn't be read. */
            error: string;
            /** Format: uuid */
            event_id: string;
            /** @description The stored type, such as `platform_location_failing`. */
            event_type: string;
            /**
             * Format: uuid
             * @description The location target the event names, when it names one that can be read.
             */
            location_id?: string | null;
            /** Format: date-time */
            occurred_at: string;
            /** Format: int64 */
            storage_id: number;
            target?: string | null;
        };
        /** @description A run row the store holds but can't read, such as one whose stored request no longer decodes. Listings name it here rather than leave it out or fail whole. */
        UnreadableRun: {
            /** @description Why the row couldn't be read. */
            error: string;
            /**
             * Format: date-time
             * @description When it was queued; a page counts it with its runs when it pages on.
             */
            queued_at: string;
            /** Format: uuid */
            run_id: string;
        };
        Value: unknown;
        /** @description One selector value and the number of nodes it selects. */
        VocabularyEntry: {
            /** Format: int64 */
            count: number;
            value: string;
        };
        /** @description One reason a member waits: `from_node` of `upstream_job` feeds its `to_node`, directly or through nodes no member selects. */
        WaitReason: {
            from_node: string;
            to_node: string;
            upstream_job: string;
        };
        /** @description Unfinished work's last reported step, absent until its location reports one, and its age. */
        WorkProgress: {
            /** Format: int64 */
            elapsed_seconds: number;
            step?: string | null;
        };
        /** @description One resource unit visible to a person allowed to plan on this target. */
        WorkerCapacity: {
            attributes: {
                [key: string]: string;
            };
            divisible: boolean;
            enforcement: string;
            /** Format: uuid */
            host_id: string;
            kind: string;
            /** Format: date-time */
            last_seen_at: string;
            /** Format: int64 */
            live_free_bytes?: number | null;
            /** Format: int64 */
            memory_bytes: number;
            offline?: boolean | null;
            /** Format: double */
            total_capacity: number;
            unit_id: string;
        };
        /** @description One operation's control database writes over the last minute. */
        WriterOperationSummary: {
            hold_ms: components["schemas"]["WriterTimes"];
            /** @description The API route the writes served, or `background work`. */
            operation: string;
            /** Format: int64 */
            turns: number;
            wait_ms: components["schemas"]["WriterTimes"];
        };
        /** @description One server's control database writes over the last minute: how many writers wait for a turn, and how long writers waited for their turn and held the writer lock, overall and by operation. */
        WriterSummary: {
            /** @description How long writers held the writer lock, in milliseconds. */
            hold_ms: components["schemas"]["WriterTimes"];
            /** Format: date-time */
            longest_hour_ended_at?: string | null;
            /**
             * Format: int64
             * @description Longest completed hold in the past hour, in milliseconds.
             */
            longest_hour_ms?: number | null;
            longest_hour_operation?: string | null;
            /** @description The same by operation, the longest total wait and hold first. */
            operations: components["schemas"]["WriterOperationSummary"][];
            /**
             * Format: int64
             * @description This server's over-budget writes since midnight UTC or server start, whichever came later.
             */
            over_budget_today?: number;
            /**
             * Format: int64
             * @description The most writers waiting at once.
             */
            peak_waiting: number;
            /**
             * Format: int64
             * @description Turns writers asked for.
             */
            turns: number;
            /** @description How long writers waited for their turn, in milliseconds. */
            wait_ms: components["schemas"]["WriterTimes"];
            /**
             * Format: int64
             * @description Writers waiting for a turn now.
             */
            waiting: number;
            /**
             * Format: int64
             * @description How far back the summary looks, in seconds.
             */
            window_seconds: number;
        };
        /** @description The median, 95th percentile and longest of some writer times, in whole milliseconds; all zero when there were none. */
        WriterTimes: {
            /** Format: int64 */
            max: number;
            /** Format: int64 */
            p50: number;
            /** Format: int64 */
            p95: number;
        };
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    readArtifactStores: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Each target's artifact store, as configured and probed just now; never its credentials */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArtifactStoreSource"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listRoleDefinitions: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Built-in roles, then the target's published custom roles */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RoleOverview_RoleOverviewGrant_Action"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPeople: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonSummary"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    changeAdministrator: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path: {
                principal_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdministratorChange"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listRoleHoldings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RoleHoldings"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    assignBuiltinRole: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RoleAssignmentRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readServerSettings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServerSettings"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listServiceAccounts: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceAccountSummary"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    createServiceAccount: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewServiceAccount"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["IssuedServiceKey"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    setServiceAccountDisabled: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path: {
                principal_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ServiceAccountState"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceAccountSummary"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    rotateServiceAccountKey: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path: {
                principal_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ServiceKeyRotation"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["IssuedServiceKey"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    revokeServiceAccountKey: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path: {
                principal_id: string;
                key_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceAccountSummary"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    setServiceAccountRole: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path: {
                principal_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ServiceAccountRole"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceAccountSummary"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    approveCliLogin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CliLoginApprovalRequest"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    claimCliLogin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CliLoginClaimRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CliLoginSessionResponse"];
                };
            };
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    startCliLogin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CliLoginStartRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StartedLogin"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    readLoginMode: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginModeAnswer"];
                };
            };
            /** @description People sign in on this server */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    logoutSession: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    oidcIdentity: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ExternalIdentityResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    loginOidc: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            303: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    changePassword: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordChangeRequest"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    loginPassword: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordLoginRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PasswordSessionResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    createPasswordPerson: {
        parameters: {
            query?: never;
            header: {
                /** @description Session CSRF token */
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordPersonRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonCreated"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    currentSession: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SessionIdentity"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthenticationDenial"];
                };
            };
        };
    };
    readSecurityAudit: {
        parameters: {
            query?: {
                /** @description Exclusive storage-order cursor */
                after?: number;
                /** @description Exclusive upper cursor; when set, the page is newest first */
                before?: number;
                limit?: number;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SecurityAuditEvent"][];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readBootstrap: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ControlBootstrap"];
                };
            };
            /** @description Session rejected or person disabled */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listRunAcknowledgements: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Runs marked handled in the last week */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunAcknowledgement"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    acknowledgeRun: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AcknowledgementRequest"];
            };
        };
        responses: {
            /** @description Whether the run's acknowledgement changed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description The run is not in this location and target, or the event ID was reused */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listAttentionAcknowledgements: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Conditions marked handled within two snoozes, lapsed ones included, and the snooze */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AttentionAcknowledgements"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    acknowledgeAttention: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AttentionAcknowledgementRequest"];
            };
        };
        responses: {
            /** @description Whether the condition's acknowledgement changed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description The key, shape or reason is invalid, or the event ID was reused */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    subscribeChanges: {
        parameters: {
            query?: {
                /** @description JSON with the run page query and expanded group IDs. Use the total loaded limit from the newest match, without a cursor. */
                view?: string;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description changed events: all, runs, run:<id>, ticks, snapshot:<location>, node_status:<target>, and a keepalive event every 15 s. runs: a run was queued, started, ended or otherwise changed state; run:<id>: anything about that one run changed, its nodes and output included; a group run's members each have their own. Refetch REST on all/reconnect; no durable cursor. node_status carries version, previous_version and the changed states (empty when none changed), or full: refetch node states when full is set or previous_version is not the version held. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": components["schemas"]["ChangeNotice"];
                };
            };
            /** @description Session rejected or person disabled */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description View does not cover every node of this target */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonChecks: {
        parameters: {
            query?: never;
            header?: {
                /** @description An ETag from an earlier response; 304 while every check's newest result is unchanged */
                "If-None-Match"?: string | null;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The newest success or failure of every check */
            200: {
                headers: {
                    /** @description "<snapshot_id>:<digest of the body>", or "<digest>" before the first publication */
                    ETag?: string;
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DecidedNode"][];
                };
            };
            /** @description Unchanged since the If-None-Match ETag */
            304: {
                headers: {
                    ETag?: string;
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonCheckHistory: {
        parameters: {
            query?: {
                /** @description Maximum results, newest first; defaults to 50, capped at 1000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                binding_key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Empty for an unknown check */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DecidedNode"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonCheckEvidence: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                binding_key: string;
                event_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Null: asset checks keep no rows */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readDiscovered: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": null | components["schemas"]["DiscoveredReadback"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonLocationHealth: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description This target's state and the newest check-ins of its location worker */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonLocationHealth_AssetLocationState_ProblemFact_NoExtra_AssetReport_NoExtra"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonJobs: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["JobRecord_AssetDocument"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonJob: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                job_key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["JobDetailRecord_AssetDocument_Vec_AssetDocument"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view on every current node of the target */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description No published job by that name */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonLostRunBlocks: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Every lost run still blocking nodes on the target, the oldest loss first */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LostRunBlock"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonRunNodeErrors: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RunNodeErrorsRequest"];
            };
        };
        responses: {
            /** @description Each asked node's error, refusal, or neither when it is not in that run, in the order asked */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunNodeErrorRead"][];
                };
            };
            /** @description Asked for none or more than 100 nodes */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonNodeStates: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Every current node's latest success or failure at the state version node_status events continue from */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NodeStatesRecord_AssetNodeState_NoExtra"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonCatalogNodes: {
        parameters: {
            query?: never;
            header?: {
                /** @description An ETag from an earlier response; 304 when the snapshot is unchanged */
                "If-None-Match"?: string | null;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Every asset and check of the current snapshot without its state, which node-states serves; empty before the first publication */
            200: {
                headers: {
                    /** @description "<snapshot_id>"; absent before the first publication */
                    ETag?: string;
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetNode"][];
                };
            };
            /** @description Unchanged since the If-None-Match ETag */
            304: {
                headers: {
                    ETag?: string;
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonNodeCode: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                node_key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The node's file, its lines and their text, as the current snapshot published them */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NodeCode"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description No such node the person may view, or no source published for it */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonNodeRuns: {
        parameters: {
            query?: {
                /** @description Maximum recent runs; defaults to 100, capped at 1000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                node_key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Runs that built the node, newest first */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NodeRunRecord"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonProviders: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Declared providers without setting values */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ProvidersRead"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPublicationGroups: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PublicationGroup"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonPublications: {
        parameters: {
            query?: {
                /** @description Newest first, serving first when unfiltered; defaults to 20, capped at 100 */
                limit?: number;
                /** @description Snapshot name, including folder snapshots under default */
                name?: string;
                /** @description Exclusive target_generation from the last row */
                before_generation?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PublicationSummary"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    requestRepublish: {
        parameters: {
            query?: {
                /** @description Seconds to wait for the new snapshot or the publish error, at most 60; 0 or absent returns at once */
                wait?: number;
            };
            header: {
                "x-dgn-csrf": string;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PersonWorkRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RepublishStatus"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description The location isn't checking in */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readRepublish: {
        parameters: {
            query?: {
                /** @description Seconds to wait while the republish is pending, at most 60 */
                wait?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                request_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": null | components["schemas"]["RepublishStatus"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonRuns: {
        parameters: {
            query?: {
                /** @description Page size; defaults to 100, capped at 1000 */
                limit?: number;
                /** @description With before_run_id: continue after this run of the previous page */
                before_queued_at?: string;
                before_run_id?: string;
                /** @description Only runs of this job */
                job_key?: string;
                /** @description Only direct children of this run */
                parent_run_id?: string;
                /** @description Newest run per job or trigger, before paging. Choose job or trigger. */
                latest_by?: string;
                /** @description List queued runs in claim order, each with its position and what it waits on */
                queued?: boolean;
                /** @description List only the runs that select this node key, newest first; pages with the before_* pair */
                node?: string;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Runs newest first, or the queue in claim order, and a marker for each row of the same window that can't be read */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunListing_AssetRunRecord"];
                };
            };
            /** @description Only one of the before_* pair was given, or a cursor or node with queued */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonRunPage: {
        parameters: {
            query?: {
                /** @description JSON object with tab, filter, since, until, includeChildren, parentRunId, cursor and limit (default 50, maximum 1000). Continue with next_cursor. */
                query?: string;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Filtered runs newest first, with active and queued counts from the newest window before the tab filter */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunPage_AssetRunRecord"];
                };
            };
            /** @description Invalid filter or cursor */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonRunCheckEvidence: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
                /** @description One check result of this run */
                result_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The rows the run kept of the check's result */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run or check result not found; asset checks keep no rows */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonRunEdges: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Lineage between the run's nodes, and its member runs' for a group, from the snapshots they were pinned to */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunEdgeRecord"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonRunEvents: {
        parameters: {
            query?: {
                /** @description Return events after this storage cursor */
                after?: number;
                /** @description Maximum events; defaults to 1000, capped at 5000 */
                limit?: number;
                /** @description Comma-separated event types to return, such as `node_finished`; every type when absent */
                types?: string;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Event metadata oldest first */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetRunEvent"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonRunFamily: {
        parameters: {
            query?: {
                /** @description The `version` of the last answer; without it, every run. */
                since?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The run, its group run, its member runs, the run it reruns and its reruns: the ids of all of them, newest first, and the runs changed since `since`; every run, marked full, without `since` or when it is newer than the family's version */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FamilyPage_AssetRunRecord"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found in this location and target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    followPersonRun: {
        parameters: {
            query?: {
                /** @description Events after this storage cursor; defaults to 0, every event. */
                events_after?: number;
                /** @description Maximum events; defaults to 1000, capped at 5000. */
                events_limit?: number;
                /** @description Comma-separated event types to return; every type when empty. */
                event_types?: string;
                /** @description Read the run's output too: its index, and its lines from `output_from` or the last of them. */
                output?: boolean;
                /** @description The first output line to read, from 1; the last lines when absent. */
                output_from?: number;
                /** @description Maximum output rows, at most 2,000. */
                output_limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The run's events since the cursor given, and its output when asked; each part is authorized and audited as its own read is */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetRunFollow"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonLostRunBlocks: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The lost runs still blocking nodes the run failed with R015, and the nodes it still blocks if it is lost itself */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LostRunBlocks"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonRunNodeChanges: {
        parameters: {
            query?: {
                /** @description The `version` of the last answer; without it, every node. */
                since?: number;
                /** @description Only without `since`: maximum nodes across the family, oldest run first. Restart paging if `version` or `family_size` changes. */
                limit?: number;
                /** @description Only without `since`: nodes already read across the family. */
                offset?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Changed nodes by run, oldest run first. Initial pages are partial: accumulate them while version and family_size match. An unpaged initial read or an invalid change cursor returns every node, marked full. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunNodeChanges_AssetRunNodes"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonRunNodes: {
        parameters: {
            query?: {
                limit?: number;
                offset?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetNodeRecord"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonRunNodeError: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
                node_key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunNodeFailure"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on the node */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Node not found in this run */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonRunOutput: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetRunOutput"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on every node the run selected */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    downloadPersonRunOutput: {
        parameters: {
            query: {
                node: string;
                stream?: components["schemas"]["OutputStream"];
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The node's whole stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/plain": string;
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on every node the run selected */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The server keeps no run output */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonRunOutputIndex: {
        parameters: {
            query?: {
                node?: string;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RunOutputIndex"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on every node the run selected */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonRunOutputLines: {
        parameters: {
            query?: {
                /** @description The node key, or `run`; leave it out to read the whole run's output. */
                node?: string;
                /** @description Only this stream's lines, keeping their numbers. */
                stream?: components["schemas"]["OutputStream"];
                /** @description Read forwards from this line, from 1. */
                from?: number;
                /** @description Read the rows that end just before this line. */
                before?: number;
                /** @description Read the last rows. */
                tail?: boolean;
                /** @description How many rows to read, at most 2,000. */
                limit?: number;
                /** @description Fold four or more lines that are the same but for their numbers into one row. */
                collapse?: boolean;
                /** @description A line to keep open, with three lines either side, when folding. */
                around?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OutputPage"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on every node the run selected */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The server keeps no run output */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    countPersonRunOutputMatches: {
        parameters: {
            query: {
                node: string;
                stream?: components["schemas"]["OutputStream"];
                text: string;
                /** @description Count from this line on. */
                from?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OutputMatches"];
                };
            };
            /** @description Empty search text */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on every node the run selected */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The server keeps no run output */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    searchPersonRunOutput: {
        parameters: {
            query: {
                node: string;
                stream?: components["schemas"]["OutputStream"];
                text: string;
                /** @description Look from this line, which a forward search includes, as a backward one does. */
                from?: number;
                direction?: "forward" | "backward";
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OutputSearch"];
                };
            };
            /** @description Empty search text */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Needs view.evidence on every node the run selected */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The server keeps no run output */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonRunRootFailures: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A group run's root failures by job and node, each with the other jobs and the nodes held back because of it; empty while no member has failed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["JobGroupRootFailure"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Run not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    evaluateSelection: {
        parameters: {
            query?: {
                /** @description Space-separated selectors, as `dgn build -s` takes them; empty selects every node */
                select?: string;
                /** @description Space-separated selectors, as `--exclude` takes them */
                exclude?: string;
                /** @description Sorted keys to skip */
                offset?: number;
                /** @description Page size; defaults to 1,000, clamped to 1..10,000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The selected keys, or why the selectors are refused */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SelectionEvaluation"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPastRuns: {
        parameters: {
            query?: {
                /** @description Comma-separated run IDs, each full or a unique prefix of at least 8 characters */
                ids?: string;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Asset selectors name no past runs: empty for no IDs, otherwise an error */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PastRunsRead_Value"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readSelectionVariables: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Empty: asset projects declare no variables */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SelectionVariables"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readSelectionVocabulary: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetVocabulary"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonSensorEvents: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                name: string;
                limit: number | null;
                latest: boolean | null;
                event: string | null;
                run: string | null;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The published sensor and the chosen events, newest first; reading them changes nothing */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetDocument"];
                };
            };
            /** @description More than one of latest, event and run */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description No such sensor, event or matching run, and why */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    dismissSkippedEvent: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SkippedEventDismissalRequest"];
            };
        };
        responses: {
            /** @description Whether the skipped stored event's problem was dismissed now; it stays in the history */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description No such skipped event, one of another target, or the event ID was reused */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readPersonSnapshotDocument: {
        parameters: {
            query?: never;
            header?: {
                /** @description The ETag of a document already read */
                "If-None-Match"?: string | null;
            };
            path: {
                location_id: string;
                target: string;
                /** @description A document kind the host serves at target level */
                kind: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The current snapshot's document of this kind; its ETag is the snapshot id */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description The current snapshot is still the one If-None-Match names */
            304: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description No such target-level kind, no current snapshot, or no document of this kind in it */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listSnapshotNames: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SnapshotNames"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readNamedProject: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                name: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NamedProject"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    readNamedNode: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
                name: string;
                node_key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NamedNode"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description No such node in this snapshot */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    evaluateNamedSelection: {
        parameters: {
            query?: {
                select?: string;
                exclude?: string;
                offset?: number;
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                name: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SelectionEvaluation"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonSnapshots: {
        parameters: {
            query?: {
                /** @description Maximum recent publications; defaults to 20, capped at 100 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Publications newest first, each with its changed nodes and roles */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PublishedSnapshot_AssetDocument"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonTargetTicks: {
        parameters: {
            query: {
                /** @description Earliest scheduled time */
                since: string;
                /** @description Maximum ticks per trigger; defaults to 200, capped at 1000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Each current trigger's newest ticks, newest first */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TickRecord"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonTriggers: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Published triggers with their newest tick */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonTriggerRecord_AssetDocument"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    listPersonTriggerChanges: {
        parameters: {
            query?: {
                /** @description Maximum recent changes; defaults to 100, capped at 1000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                trigger_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Operator changes, newest first */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonTriggerChange"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Trigger not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonSensorState: {
        parameters: {
            query?: {
                /** @description Maximum recent checks and run requests; defaults to 100, capped at 1000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                trigger_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The cursor, recent checks newest first and requested runs */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonSensorState"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Sensor not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonTicks: {
        parameters: {
            query?: {
                /** @description Maximum recent ticks; defaults to 100, capped at 1000 */
                limit?: number;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
                trigger_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TickRecord"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Trigger not found for a person who may view the whole target */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listPersonPlatformEvents: {
        parameters: {
            query?: {
                /** @description Continue after this storage ID of the previous page */
                before?: number;
                /** @description Events to scan; defaults to 200, clamped to 1..500 */
                limit?: number;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description One scan of stored platform events newest first, without heartbeats: server-wide ones, and those of targets the person lists */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PersonPlatformEventPage"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    readPersonPlatformProblems: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Live scheduler state, and locations that went quiet, late ticks and trigger problems of targets the person lists */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PlatformProblems_AssetLocationState_NoExtra"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    setPreference: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path: {
                key: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PreferenceUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description Not a known preference */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    requestJobRun: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetJobRunRequest"];
            };
        };
        responses: {
            /** @description The run that builds what was asked, and whether it was queued now */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["JobRunResponse"];
                };
            };
            /** @description No such job, a run ID reused for another request, or selectors that leave nothing */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    cancelPersonRun: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CancelRunRequest"];
            };
        };
        responses: {
            /** @description Whether the cancel was new; replaying the same request returns false */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description The run doesn't exist or already ended, the reason is empty, or a forced cancel of a run not being cancelled */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    cancelGroupMember: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CancelMemberRequest"];
            };
        };
        responses: {
            /** @description Whether the cancel was new; replaying the same request returns false */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description The group run wasn't found, the job isn't a member, the member already ended, or the reason is empty */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    planJobRun: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetJobRunRequest"];
            };
        };
        responses: {
            /** @description The generation the run would start on, the nodes it would build, and the waiting run it would join */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["JobPlanResponse"];
                };
            };
            /** @description No such job, or selectors that leave nothing */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    rerunPersonRun: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RerunRequest"];
            };
        };
        responses: {
            /** @description Whether the rerun was new; replaying the same request returns false */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description The source run wasn't found or hasn't ended, the nodes aren't in its selection, or it has no unfinished nodes to rerun from failure */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    retryGroupMember: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RetryMemberRequest"];
            };
        };
        responses: {
            /** @description Whether the member's next attempt was new; replaying the same request returns false */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description The group run has ended, the job hasn't started, is being cancelled or isn't a member, or it has no unfinished nodes */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    confirmAssetRetry: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ConfirmRetry"];
            };
        };
        responses: {
            /** @description Whether the retry was new */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    planAssetRetry: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RetryMemberRequest"];
            };
        };
        responses: {
            /** @description The retry on the current version, or null to keep its checkout */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": null | components["schemas"]["RetryPlan"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    confirmStatementsStopped: {
        parameters: {
            query?: never;
            header: {
                "x-csrf": string;
            };
            path: {
                run_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ConfirmStoppedRequest"];
            };
        };
        responses: {
            /** @description The nodes the confirmation cleared; replaying it returns them again with applied false */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ConfirmedStopped"];
                };
            };
            /** @description The run wasn't found, wasn't lost, no longer blocks a node, or the reason is empty */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    changeTrigger: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TriggerChangeRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MutationResponse"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    changeTriggers: {
        parameters: {
            query?: never;
            header: {
                "x-dgn-csrf": string;
            };
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TriggerChangeBatch"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TriggerBatchResponse"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
            /** @description Some sensors need a choice of catching up or skipping; nothing changed */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TriggerChoiceNeededBody"];
                };
            };
        };
    };
    readHealth: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Every component is healthy */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HealthReport"];
                };
            };
            /** @description A component is degraded or the control database is unavailable */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HealthReport"];
                };
            };
        };
    };
    readHealthDetails: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HealthDetails"];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    workerCapacity: {
        parameters: {
            query?: {
                include_offline?: boolean;
            };
            header?: never;
            path: {
                location_id: string;
                target: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Sandbox worker capacity for this target, live only by default */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkerCapacity"][];
                };
            };
            /** @description Session rejected */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ApiErrorBody"];
                };
            };
        };
    };
    leases: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                run_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Lease"][];
                };
            };
            /** @description Invalid credential */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Run not authorized */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    livez: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The server process is running */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/plain": string;
                };
            };
        };
    };
}
