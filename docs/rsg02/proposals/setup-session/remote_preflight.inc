    def preflight(self):
        actual=json.loads(self.call(['docker','inspect','azums-staging-api-1']))[0]
        require(actual['Image']==self.image and actual['State']['Running'], 'tested API must be running')
        require(len(actual['Mounts'])==3, 'no provider/operator authority on ordinary API')
        require(self.sql("SELECT count(*)||'|'||max(version) FROM _sqlx_migrations WHERE success;")=='74|74', 'exact schema74 required')
        require(self.sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='"+G+"';")=='unknown|1|true','original unknown guard retained')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='"+G+"' AND (state<>'expired' OR closed_at IS NULL OR dispatch_attempts<>0 OR reserved_at IS NOT NULL OR dispatch_started_at IS NOT NULL OR provider_activity IS NOT NULL);")=='0','every previous window must be closed and never reserved')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id IN('e285f262-5e19-464c-a2d4-526b01feec1c','f304f991-ba19-400b-85e6-334f6a06808c') AND attempt_id='"+G+"';")=='2','both historical unused windows retained')
        require(self.sql("SELECT (SELECT count(*) FROM turnkey_native_provider_replies)+(SELECT count(*) FROM turnkey_oneoff_resolutions WHERE attempt_id='"+G+"')+(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='"+ORG+"');")=='0','no provider reply, resolution or connected account may be bypassed')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id='"+W+"';")=='0','this exact new window cannot be reused')
        ordinal=self.config['preparation_ordinal']
        if ordinal==1:
            require(self.sql("SELECT count(*) FROM turnkey_native_setup_sessions WHERE attempt_id='"+G+"';")=='0','first session must not exist')
            self.setup_expiry=None
        else:
            query="SELECT expires_epoch FROM turnkey_native_setup_sessions WHERE id='"+SETUP+"' AND attempt_id='"+G+"' AND founder_decision_sha256='"+self.config['founder_decision_sha256']+"' AND reviewed_policy_sha256='"+POLICY+"' AND maximum_preparations=3;"
            value=self.sql(query);require(value.isdigit(),'same exact bounded session required')
            self.setup_expiry=int(value);require(self.setup_expiry>int(time.time())+360,'original session expiry cannot be extended')
        os.umask(0o077)
        if self.folder.exists():
            require(self.config.get('unarmed_preflight_continuation') is True,'previous transport requires proven unarmed continuation')
            require(not any((self.folder/name).exists() for name in ['review-native-window.json','setup-preparation-started.json','prepare-started.json','reserve-started.json','submit-started.json']),'authority or dispatch may not be retried')
            prior=json.loads((self.folder/'execution.json').read_text())
            require(prior['window_id']==W and prior['source_sha256']==SOURCE and prior['founder_decision_sha256']==self.config['founder_decision_sha256'],'exact same unarmed request required')
            save(self.folder/('unarmed-continuation-'+str(self.config['transport_run'])+'.json'),{'provider_requests':0,'window_id':W,'authority_issued':False})
        else:
            self.folder.mkdir(mode=0o700)
            save(self.folder/'execution.json',{'window_id':W,'session_id':SETUP,'preparation_ordinal':ordinal,'source_sha256':SOURCE,'founder_decision_sha256':self.config['founder_decision_sha256'],'provider_creation_limit':1,'funds_authorized':False,'started_epoch':int(time.time())})
        return {'status':'PASS_NATIVE74_PREFLIGHT_NO_WINDOW_ISSUED','provider_reads':0,'window_started':False,'server_epoch':int(time.time())}

