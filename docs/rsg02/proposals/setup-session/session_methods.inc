    def append_review(self, approval):
        require(not (self.folder/'setup-preparation-started.json').exists(), 'preparation already consumed')
        for key in ['founder_decision_sha256','reviewed_policy_sha256']:
            require(re.fullmatch('[a-f0-9]{64}',approval[key]) is not None, 'exact reviewed digests required')
        issued,expires=approval['issued_epoch'],approval['expires_epoch']
        require(type(issued) is int and type(expires) is int and 360<expires-issued<=900, 'original bounded expiry required')
        ordinal=self.config['preparation_ordinal']
        planned=PLANS[ordinal-1]
        if ordinal==1:
            setup_expiry=min(issued+1800,self.config['execution_expires_epoch']-60)
            require(setup_expiry>=expires, 'setup must bound its first preparation')
            statement="INSERT INTO turnkey_native_setup_sessions(id,attempt_id,founder_decision_sha256,reviewed_policy_sha256,maximum_preparations,issued_epoch,expires_epoch) VALUES('"+SETUP+"','"+G+"','"+approval['founder_decision_sha256']+"','"+approval['reviewed_policy_sha256']+"',3,"+str(issued)+","+str(setup_expiry)+");"
        else:
            statement=''
        statement="BEGIN;"+statement+"INSERT INTO turnkey_native_setup_preparations(id,session_id,ordinal,window_id,disposition_id,issued_epoch,expires_epoch) VALUES('"+planned['preparation_id']+"','"+SETUP+"',"+str(ordinal)+",'"+W+"','"+D+"',"+str(issued)+","+str(expires)+");COMMIT;"
        save(self.folder/'setup-preparation-started.json',{'session_id':SETUP,'preparation_ordinal':ordinal,'statement_sha256':hashlib.sha256(statement.encode()).hexdigest(),'automatic_retry':False})
        args=['docker','run','--pull=never','--rm','-i','--user','10001:10001','--network','azums-staging_backend',
          '--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',
          '--ulimit','core=0','--tmpfs','/tmp:size=16m','-e','PGCONNECT_TIMEOUT=5',
          '--mount','type=bind,source='+str(self.foundation/'private/operator_database_url')+',target=/run/secrets/operator_database_url,readonly',
          self.pg,'sh','-c','export PGOPTIONS="-c statement_timeout=10000 -c lock_timeout=1000"; exec psql "$(cat /run/secrets/operator_database_url)" -XqAt -v ON_ERROR_STOP=1']
        self.call(args,30,input=statement.encode())
        save(self.folder/'setup-preparation-result.json',{'session_id':SETUP,'preparation_ordinal':ordinal,'appended':True,'expires_epoch':expires})

