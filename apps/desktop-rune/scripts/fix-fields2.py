import io
p = 'src/tools/fields.rs'
s = io.open(p, encoding='utf-8').read()

# SQL dialects that the formatter actually has.
old = '''const SQL_DIALECTS: &[Choice] = &[
    choice("sql", "Standard SQL", "Standard SQL"),
    choice("mysql", "MySQL", "MySQL"),
    choice("mariadb", "MariaDB", "MariaDB"),
    choice("postgresql", "PostgreSQL", "PostgreSQL"),
    choice("sqlite", "SQLite", "SQLite"),
    choice("tsql", "SQL Server (T-SQL)", "SQL Server (T-SQL)"),
    choice("plsql", "Oracle (PL/SQL)", "Oracle (PL/SQL)"),
    choice("bigquery", "BigQuery", "BigQuery"),
    choice("redshift", "Redshift", "Redshift"),
    choice("snowflake", "Snowflake", "Snowflake"),
    choice("spark", "Spark SQL", "Spark SQL"),
    choice("duckdb", "DuckDB", "DuckDB"),
];'''
new = '''const SQL_DIALECTS: &[Choice] = &[
    choice("sql", "Standard SQL", "Standard SQL"),
    choice("mysql", "MySQL", "MySQL"),
    choice("postgresql", "PostgreSQL", "PostgreSQL"),
    choice("sqlite", "SQLite", "SQLite"),
    choice("mariadb", "MariaDB", "MariaDB"),
    choice("tsql", "SQL Server (T-SQL)", "SQL Server (T-SQL)"),
    choice("plsql", "Oracle (PL/SQL)", "Oracle (PL/SQL)"),
    choice("bigquery", "BigQuery", "BigQuery"),
    choice("db2", "DB2", "DB2"),
    choice("hive", "Hive", "Hive"),
    choice("singlestore", "SingleStoreDB", "SingleStoreDB"),
    choice("trino", "Trino", "Trino"),
];'''
if old not in s:
    print('sql choices missing')
else:
    s = s.replace(old, new)

# HMAC secret field
old_hmac = '''        "hmac_generator" => vec![
            field(
                "algorithm",
                "算法",
                "Algorithm",
                FieldKind::Select(HASH_ALGOS),
                FieldDefault::Text("sha256"),
            ),
            field(
                "encoding",
                "输出编码",
                "Encoding",
                FieldKind::Select(HASH_ENCODINGS),
                FieldDefault::Text("hex"),
            ),
        ],'''
new_hmac = '''        "hmac_generator" => vec![
            field(
                "algorithm",
                "算法",
                "Algorithm",
                FieldKind::Select(HASH_ALGOS),
                FieldDefault::Text("sha256"),
            ),
            field(
                "encoding",
                "输出编码",
                "Encoding",
                FieldKind::Select(HASH_ENCODINGS),
                FieldDefault::Text("hex"),
            ),
            field(
                "secret",
                "密钥",
                "Secret",
                FieldKind::Secret {
                    placeholder_zh: "HMAC 密钥",
                    placeholder_en: "HMAC secret",
                    width: 220.0,
                },
                FieldDefault::Text(""),
            ),
        ],'''
if old_hmac not in s:
    print('hmac fields missing')
else:
    s = s.replace(old_hmac, new_hmac)

# OTP counter field
old_otp = '''            field(
                "period",
                "周期 (秒)",
                "Period (s)",
                FieldKind::Number {
                    min: 10.0,
                    max: 120.0,
                    step: 1.0,
                },
                FieldDefault::Number(30.0),
            ),
        ],'''
new_otp = '''            field(
                "period",
                "周期 (秒)",
                "Period (s)",
                FieldKind::Number {
                    min: 10.0,
                    max: 120.0,
                    step: 1.0,
                },
                FieldDefault::Number(30.0),
            ),
            field(
                "counter",
                "HOTP 计数器",
                "HOTP counter",
                FieldKind::Number {
                    min: 0.0,
                    max: 1_000_000.0,
                    step: 1.0,
                },
                FieldDefault::Number(0.0),
            ),
        ],'''
if old_otp not in s:
    print('otp fields missing')
else:
    s = s.replace(old_otp, new_otp)

# Remove unimplemented PNG lossy controls and JSON minifier strip_comments.
s = s.replace('''            field(
                "lossy",
                "有损",
                "Lossy",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "quality",
                "有损质量",
                "Lossy quality",
                FieldKind::Number {
                    min: 10.0,
                    max: 100.0,
                    step: 1.0,
                },
                FieldDefault::Number(80.0),
            ),
''', '')
s = s.replace('''            field(
                "strip_comments",
                "移除注释",
                "Strip comments",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
''', '')

io.open(p, 'w', encoding='utf-8').write(s)

# HMAC run uses secret field; OTP counter field used already.
p = 'src/tools/run.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace('''    let (message, secret) = input
        .split_once('\n')
        .ok_or_else(|| "input must be two lines: message, then secret".to_string())?;
    ok(compute(message, secret, algorithm, encoding))''', '''    let secret = param_str(values, "secret");
    ok(compute(input, secret, algorithm, encoding))''')
io.open(p, 'w', encoding='utf-8').write(s)
print('done')
