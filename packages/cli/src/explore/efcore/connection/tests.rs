use super::{Connection, Read, SecretsId, Source};
use crate::explore::efcore::factories;

#[test]
fn a_factory_is_classified_by_the_connection_string_it_needs() {
    let classify = |body: &str| {
        let found = factories(&format!(
            "class F : IDesignTimeDbContextFactory<ShopDb>\n{{\n    public ShopDb CreateDbContext(string[] args)\n    {{\n        {body}\n    }}\n}}\n"
        ));
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].1.clone()
    };
    let environment = |variable: &str| {
        Connection::Read(Read {
            from: Some(format!("the environment variable {variable}")),
            source: Source::Environment(Some(variable.to_owned())),
        })
    };
    let read = |from: &str| {
        Connection::Read(Read {
            from: Some(from.to_owned()),
            source: Source::Unknown,
        })
    };
    assert_eq!(
        classify("o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\") ?? throw new Exception());"),
        environment("ORDERS_DB")
    );
    assert_eq!(
        classify("o.UseSqlServer(configuration[\"ConnectionStrings:Orders\"]);"),
        read("the configuration key ConnectionStrings:Orders")
    );
    assert_eq!(
        classify("var c = settings.MySql?.ConnectionString; if (c is null) throw new Exception(); o.UseMySql(c);"),
        read("settings.MySql?.ConnectionString")
    );
    assert_eq!(
        classify("o.UseNpgsql(args[0]);"),
        Connection::Read(Read {
            from: None,
            source: Source::Arguments
        })
    );
    // Its arguments directly, though it builds configuration from the environment too.
    assert_eq!(
        classify("var c = new ConfigurationBuilder().AddEnvironmentVariables().Build(); o.UseNpgsql(args[0]);"),
        Connection::Read(Read {
            from: None,
            source: Source::Arguments
        })
    );
    // An environment variable it doesn't name with a literal.
    assert_eq!(
        classify("o.UseNpgsql(Environment.GetEnvironmentVariable(Variable));"),
        Connection::Read(Read {
            from: None,
            source: Source::Environment(None)
        })
    );
    // A lookup in a comment or a string isn't one it makes.
    assert_eq!(
        classify(
            "// o.UseNpgsql(Environment.GetEnvironmentVariable(\"OLD_DB\"));\n o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\"));"
        ),
        environment("ORDERS_DB")
    );
    assert_eq!(
        classify(
            "// Was Environment.GetEnvironmentVariable(\"OLD_DB\").\n o.UseNpgsql(\"\"\"Host=h;Note=GetEnvironmentVariable(\"X\")\"\"\");"
        ),
        Connection::Unread
    );
    // A constant named ConnectionString is in the code, not read from outside; reading the model never connects.
    assert_eq!(
        classify("const string ConnectionString = \"Host=localhost;Database=shop\"; o.UseNpgsql(ConnectionString);"),
        Connection::Unread
    );
    // SQLite needs nothing outside the build when what it reads falls back to a literal, and something when not.
    assert_eq!(
        classify("o.UseSqlite(settings.Sqlite?.ConnectionString ?? \"Data Source=:memory:\");"),
        Connection::Local
    );
    assert_eq!(
        classify("var c = Environment.GetEnvironmentVariable(\"SHOP_DB\") ?? throw new Exception(); o.UseSqlite(c);"),
        environment("SHOP_DB")
    );
    // EF Core's in-memory provider has no relational model to read.
    assert_eq!(classify("o.UseInMemoryDatabase(\"Orders\");"), Connection::NonRelational);
    // Each factory in a file by its own class.
    let file = "class ShopFactory : IDesignTimeDbContextFactory<ShopDb>\n{\n    public ShopDb CreateDbContext(string[] args) => new(o.UseNpgsql(Environment.GetEnvironmentVariable(\"SHOP_DB\")));\n}\n\nclass AuditFactory : IDesignTimeDbContextFactory<AuditDb>\n{\n    public AuditDb CreateDbContext(string[] args) => new(o.UseSqlite(\"Data Source=:memory:\"));\n}\n";
    assert_eq!(
        factories(file),
        [
            ("ShopDb".to_owned(), environment("SHOP_DB")),
            ("AuditDb".to_owned(), Connection::Local)
        ]
    );
}

#[test]
fn a_connection_string_is_set_by_the_configuration_sources_its_factory_adds() {
    // A settings class beside the factory builds the configuration and binds a section of it.
    let settings = |sources: &str| {
        format!(
            concat!(
                "public class SettingsFactory\n",
                "{{\n",
                "    public ShopSettings Settings {{ get; }} = new();\n",
                "    public SettingsFactory(string[] args)\n",
                "    {{\n",
                "        var config = new ConfigurationBuilder(){sources}.Build();\n",
                "        config.GetSection(\"Shop\").Bind(Settings);\n",
                "    }}\n",
                "}}\n",
                "\n",
                "public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb>\n",
                "{{\n",
                "    public ShopDb CreateDbContext(string[] args)\n",
                "    {{\n",
                "        var settings = new SettingsFactory(args).Settings;\n",
                "        var connection = settings.Postgres?.ConnectionString;\n",
                "        if (string.IsNullOrWhiteSpace(connection)) throw new Exception(\"No connection string.\");\n",
                "        return new(new DbContextOptionsBuilder<ShopDb>().UseNpgsql(connection).Options);\n",
                "    }}\n",
                "}}\n",
            ),
            sources = sources
        )
    };
    let source = |sources: &str| match &factories(&settings(sources))[..] {
        [(_, Connection::Read(Read { from, source }))] => {
            assert_eq!(from.as_deref(), Some("settings.Postgres?.ConnectionString"));
            source.clone()
        }
        found => panic!("{found:?}"),
    };
    let key = Some("Shop:Postgres:ConnectionString".to_owned());
    // User secrets and its arguments, not the environment: the secrets' id and key, never an environment variable.
    assert_eq!(
        source(".AddUserSecrets(\"shop-api\").AddCommandLine(args)"),
        Source::UserSecrets {
            id: SecretsId::Named("shop-api".to_owned()),
            key: key.clone()
        }
    );
    assert_eq!(
        source(".AddUserSecrets<SettingsFactory>()"),
        Source::UserSecrets {
            id: SecretsId::Assembly,
            key: key.clone()
        }
    );
    assert_eq!(source(".AddCommandLine(args)"), Source::Arguments);
    // The environment, with its prefix, wins: the variable that sets the key.
    assert_eq!(
        source(".AddUserSecrets(\"shop-api\").AddEnvironmentVariables(\"SHOP_\")"),
        Source::Environment(Some("SHOP_Shop__Postgres__ConnectionString".to_owned()))
    );
    // An id or prefix the code computes isn't known; an assembly's id is its project's.
    assert_eq!(
        source(".AddUserSecrets(SecretsId)"),
        Source::UserSecrets {
            id: SecretsId::Unknown,
            key: key.clone()
        }
    );
    assert_eq!(
        source(".AddUserSecrets(typeof(SettingsFactory).Assembly)"),
        Source::UserSecrets {
            id: SecretsId::Assembly,
            key: key.clone()
        }
    );
    assert_eq!(source(".AddEnvironmentVariables(Prefix)"), Source::Environment(None));
    assert_eq!(source(".AddEnvironmentVariables(\"SHOP_\" + Suffix)"), Source::Environment(None));
    // A class the factory doesn't name adds nothing to its configuration.
    let unrelated = format!(
        "{}\nclass Audit {{ IConfiguration Build() => new ConfigurationBuilder().AddEnvironmentVariables().Build(); }}\n",
        settings(".AddUserSecrets(\"shop-api\")")
    );
    assert!(matches!(
        &factories(&unrelated)[0].1,
        Connection::Read(Read {
            source: Source::UserSecrets { .. },
            ..
        })
    ));
    // A member read through `this` is under the bound section all the same.
    let qualified = settings(".AddEnvironmentVariables()").replace("settings.Postgres", "this.settings.Postgres");
    assert_eq!(
        factories(&qualified)[0].1,
        Connection::Read(Read {
            from: Some("this.settings.Postgres?.ConnectionString".to_owned()),
            source: Source::Environment(Some("Shop__Postgres__ConnectionString".to_owned())),
        })
    );
    // A type's assembly that the factory's file doesn't declare may be another project's.
    assert_eq!(
        source(".AddUserSecrets<Program>()"),
        Source::UserSecrets {
            id: SecretsId::OfType("Program".to_owned()),
            key: key.clone()
        }
    );
    assert_eq!(
        source(".AddUserSecrets(typeof(Shop.Api.Program).Assembly)"),
        Source::UserSecrets {
            id: SecretsId::OfType("Program".to_owned()),
            key: key.clone()
        }
    );
    // The key is the member's path below the bound object, under the whole chain of sections; a member that isn't
    // below it reads a key that isn't known.
    let bound = |binding: &str| {
        let code = settings(".AddEnvironmentVariables()").replace("config.GetSection(\"Shop\").Bind(Settings)", binding);
        match &factories(&code)[..] {
            [(_, Connection::Read(Read { source, .. }))] => source.clone(),
            found => panic!("{found:?}"),
        }
    };
    assert_eq!(
        bound("config.GetSection(\"Shop\").GetSection(\"Inner\").Bind(Settings)"),
        Source::Environment(Some("Shop__Inner__Postgres__ConnectionString".to_owned()))
    );
    assert_eq!(
        bound("config.GetSection(\"Shop\").Bind(Settings.Postgres)"),
        Source::Environment(Some("Shop__ConnectionString".to_owned()))
    );
    assert_eq!(bound("config.GetSection(\"Shop\").Bind(Settings.Audit)"), Source::Environment(None));
    assert_eq!(source(".AddJsonFile(\"appsettings.json\")"), Source::Unknown);
    // A source named only in a comment isn't added.
    assert_eq!(source("/* .AddEnvironmentVariables() */.AddCommandLine(args)"), Source::Arguments);
    // A factory that builds its own configuration, from a default host's (which reads the environment).
    assert_eq!(
        factories(
            "class F : IDesignTimeDbContextFactory<ShopDb>\n{\n    public ShopDb CreateDbContext(string[] args)\n    {\n        var builder = WebApplication.CreateBuilder(args);\n        return new(o.UseNpgsql(builder.Configuration.GetConnectionString(\"Shop\")));\n    }\n}\n"
        )[0]
            .1,
        Connection::Read(Read {
            from: Some("the configuration key ConnectionStrings:Shop".to_owned()),
            source: Source::Environment(Some("ConnectionStrings__Shop".to_owned())),
        })
    );
}

#[test]
fn a_factory_that_auto_detects_its_mysql_server_needs_one_running() {
    let classify = |body: &str| {
        factories(&format!(
            "class F : IDesignTimeDbContextFactory<ShopDb>\n{{\n    public ShopDb CreateDbContext(string[] args)\n    {{\n        {body}\n    }}\n}}\n"
        ))[0]
            .1
            .clone()
    };
    assert_eq!(
        classify("var c = Environment.GetEnvironmentVariable(\"SHOP_DB\"); o.UseMySql(c, ServerVersion.AutoDetect(c));"),
        Connection::Server(Some(Read {
            from: Some("the environment variable SHOP_DB".to_owned()),
            source: Source::Environment(Some("SHOP_DB".to_owned())),
        }))
    );
    // A connection string in the code still has to reach a server.
    assert_eq!(
        classify("const string C = \"Server=localhost\"; o.UseMySql(C, ServerVersion.AutoDetect(C));"),
        Connection::Server(None)
    );
    // A fixed server version doesn't connect.
    assert_eq!(
        classify("o.UseMySql(\"Server=localhost\", new MySqlServerVersion(new Version(8, 0))); // not ServerVersion.AutoDetect(c)"),
        Connection::Unread
    );
    assert!(
        Connection::Server(None).rank()
            > Connection::Read(Read {
                from: None,
                source: Source::Unknown
            })
            .rank()
    );
    assert!(Connection::Server(None).rank() < Connection::NonRelational.rank());
}
