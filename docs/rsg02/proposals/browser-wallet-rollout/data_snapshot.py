"""Stable old-column projections, full old journal rows and sequence evidence."""
import json,re

def columns(sql):
    return json.loads(sql("SELECT json_object_agg(table_name,columns) FROM(SELECT table_name,json_agg(column_name ORDER BY ordinal_position) columns FROM information_schema.columns WHERE table_schema='public' GROUP BY table_name)t;"))

def snapshot(sql,original_columns):
    rows=[]
    for table,names in sorted(original_columns.items()):
        assert all(re.fullmatch(r'[a-zA-Z_][a-zA-Z_0-9]*',name) for name in [table,*names])
        retained=','.join("'"+name+"'" for name in names)
        projection="(SELECT jsonb_object_agg(k,v) FROM jsonb_each(to_jsonb(x)) AS p(k,v) WHERE k=ANY(ARRAY["+retained+"]))"
        predicate=' WHERE x.version<=74' if table=='_sqlx_migrations' else ''
        value="SELECT count(*)||'|'||encode(sha256(convert_to(COALESCE(string_agg("+projection+"::text,E'\\n' ORDER BY "+projection+"::text COLLATE \"C\"),''),'UTF8')),'hex') FROM public.\""+table+'" x'+predicate
        rows.append("SELECT '"+table+"' AS name,("+value+") AS state")
    assert rows,'at least one original table projection required'
    # One PostgreSQL statement gives all projections one MVCC snapshot and
    # avoids a process roundtrip for every table during bounded maintenance.
    query="SELECT json_build_object('tables',(SELECT json_object_agg(name,state) FROM("+' UNION ALL '.join(rows)+")t),'sequences',(SELECT coalesce(json_agg(to_jsonb(s) ORDER BY sequencename),'[]'::json) FROM(SELECT sequencename,last_value,start_value,min_value,max_value,increment_by,cycle,cache_size FROM pg_sequences WHERE schemaname='public')s));"
    return json.loads(sql(query))
