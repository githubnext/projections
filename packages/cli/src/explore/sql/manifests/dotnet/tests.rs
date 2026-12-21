use super::*;

/// The families a project whose one `ItemGroup` holds `items` names.
fn read(items: &str) -> Vec<&'static str> {
    dotnet(&format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    {items}\n  </ItemGroup>\n</Project>"
    ))
}

#[test]
fn each_package_an_include_lists_counts() {
    assert_eq!(
        read("<PackageReference Include=\"Npgsql;Microsoft.Data.Sqlite\" Version=\"8.0.0\" />"),
        ["postgresql", "sqlite"]
    );
    assert_eq!(
        read("<PackageReference Include=\" Serilog ; Npgsql \" Version=\"8.0.0\" />"),
        ["postgresql"]
    );
}

#[test]
fn the_include_attribute_counts_wherever_it_is() {
    assert_eq!(
        read("<PackageReference IncludeAssets=\"runtime\" Include=\"Npgsql\" Version=\"8.0.0\" />"),
        ["postgresql"]
    );
    assert_eq!(
        read("<PackageReference Version=\"8\" Include=\"MySqlConnector\"><PrivateAssets>all</PrivateAssets></PackageReference>"),
        ["mysql"]
    );
    assert_eq!(read("<PackageReference IncludeAssets=\"Npgsql\" />"), Vec::<&str>::new());
}

#[test]
fn only_package_references_name_packages() {
    assert_eq!(read("<PackageReferenceMetadata Include=\"Npgsql\" />"), Vec::<&str>::new());
    assert_eq!(read("<PackageReference Include=\"NpgsqlFakeTool\" />"), Vec::<&str>::new());
    assert_eq!(
        read("<PackageReference Include=\"npgsql.entityframeworkcore.postgresql\" />"),
        ["postgresql"]
    );
    assert_eq!(read("<PackageReference Update=\"Npgsql\" Version=\"8\" />"), Vec::<&str>::new());
}

#[test]
fn a_removed_package_doesnt_count() {
    let removed = "<PackageReference Include=\"Npgsql;MySqlConnector\" />\n<PackageReference Remove=\"npgsql\" />";
    assert_eq!(read(removed), ["mysql"]);
    // A `Remove` removes only what was read before it.
    let later = "<PackageReference Remove=\"Npgsql\" />\n<PackageReference Include=\"Npgsql\" />";
    assert_eq!(read(later), ["postgresql"]);
}

#[test]
fn a_literally_false_condition_disables_an_item_or_its_group() {
    assert_eq!(
        read("<PackageReference Include=\"Npgsql\" Condition=\"false\" />"),
        Vec::<&str>::new()
    );
    assert_eq!(
        read("<PackageReference Include=\"Npgsql\" Condition=\" 'False' \" />"),
        Vec::<&str>::new()
    );
    let group = "<Project><ItemGroup Condition=\"false\"><PackageReference Include=\"Npgsql\" /></ItemGroup>\
                 <ItemGroup><PackageReference Include=\"MySqlConnector\" /></ItemGroup></Project>";
    assert_eq!(dotnet(group), ["mysql"]);
    // A disabled `Remove` removes nothing, and any other condition isn't evaluated.
    let kept = "<PackageReference Include=\"Npgsql\" />\n<PackageReference Remove=\"Npgsql\" Condition=\"false\" />";
    assert_eq!(read(kept), ["postgresql"]);
    let other = "<PackageReference Include=\"Npgsql\" Condition=\"'$(Configuration)' == 'Release'\" />";
    assert_eq!(read(other), ["postgresql"]);
}

#[test]
fn an_encoded_false_condition_is_literally_false() {
    assert_eq!(
        read("<PackageReference Include=\"Npgsql\" Condition=\"&apos;false&apos;\" />"),
        Vec::<&str>::new()
    );
    let group = "<Project><ItemGroup Condition=\" &#39;FALSE&#x27; \"><PackageReference Include=\"Npgsql\" /></ItemGroup></Project>";
    assert_eq!(dotnet(group), Vec::<&str>::new());
}
