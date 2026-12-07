use super::parse;
use crate::ast::{Arg, Kind, keyword};

#[test]
fn reads_calls_with_and_without_parentheses_and_their_blocks() {
    let source = r#"
defmodule ShopWeb.Router do
  use ShopWeb, :router

  pipeline :browser do
plug :accepts, ["html"]
plug :put_root_layout, html: {ShopWeb.Layouts, :root}
  end

  scope "/", ShopWeb do
pipe_through [:browser]
get "/", PageController, :home
resources "/users", UserController, only: [:index, :show] do
  resources "/posts", PostController
end
  end

  if Application.compile_env(:shop, :dev_routes) do
scope "/dev" do
  forward "/mailbox", Plug.Swoosh.MailboxPreview
end
  else
get("/x", X, :y)
  end
end
"#;
    let body = parse(source, "router.ex").unwrap();
    assert_eq!(body.len(), 1);
    let (name, args, block) = body[0].call().unwrap();
    assert_eq!(name, "defmodule");
    assert!(matches!(&args[0], Arg::Positional(alias) if alias.alias() == Some("ShopWeb.Router")));
    let statements = &block.unwrap().body;
    assert_eq!(statements.len(), 4);
    let (_, _, pipeline) = statements[1].call().unwrap();
    let plugs = &pipeline.unwrap().body;
    let (_, plug_args, _) = plugs[1].call().unwrap();
    assert!(matches!(&plug_args[1], Arg::Pair(key, value) if key == "html" && matches!(value.kind, Kind::Tuple(_))));
    let (scope, scope_args, scope_block) = statements[2].call().unwrap();
    assert_eq!(scope, "scope");
    assert_eq!(scope_args.len(), 2);
    let routes = &scope_block.unwrap().body;
    let (_, resources_args, nested) = routes[2].call().unwrap();
    let Arg::Pair(_, only) = &resources_args[2] else { panic!() };
    assert_eq!(only.atoms().unwrap(), vec!["index", "show"]);
    assert_eq!(nested.unwrap().body.len(), 1);
    let (condition, condition_args, branches) = statements[3].call().unwrap();
    assert_eq!(condition, "if");
    let Arg::Positional(test) = &condition_args[0] else { panic!() };
    assert_eq!(test.text, "Application.compile_env(:shop, :dev_routes)");
    assert_eq!(branches.unwrap().section("else").unwrap().len(), 1);
}

#[test]
fn reads_schema_modules_with_attributes_operators_and_functions() {
    let source = r#"
defmodule Shop.Accounts.User do
  use Ecto.Schema
  import Ecto.Changeset
  alias Shop.Orders.{Order, Item}

  @primary_key {:id, :binary_id, autogenerate: true}
  @foreign_key_type :binary_id
  @required ~w(email name)a
  @type t :: %__MODULE__{email: String.t() | nil}

  schema "users" do
field :email, :string
field :role, Ecto.Enum, values: [:admin, :member], default: :member
belongs_to :org, Shop.Org, type: :id
has_many :orders, Order, on_delete: :delete_all
timestamps(type: :utc_datetime)
  end

  def changeset(user, attrs \\ %{}) do
user
|> cast(attrs, @required)
|> validate_required(@required)
|> unique_constraint(:email)
  end

  defp check(%{valid?: true} = changeset), do: changeset
  defp other(x) when is_map(x) and not is_nil(x), do: Enum.map(x, fn {k, v} -> {k, v} end)
  def multi(x) do
case x do
  {:ok, v} ->
    v
  _ -> nil
end
  end
  def caps, do: &String.upcase/1
end
"#;
    let body = parse(source, "user.ex").unwrap();
    let (_, _, block) = body[0].call().unwrap();
    let statements = &block.unwrap().body;
    let Kind::Attribute { name, value } = &statements[3].kind else {
        panic!()
    };
    assert_eq!(name, "primary_key");
    let Kind::Tuple(items) = &value.as_ref().unwrap().kind else {
        panic!()
    };
    assert_eq!(keyword(&items[2..], "autogenerate").unwrap().bool(), Some(true));
    let schema = statements.iter().find(|s| s.call().is_some_and(|(n, ..)| n == "schema")).unwrap();
    let (_, args, block) = schema.call().unwrap();
    let Arg::Positional(table) = &args[0] else { panic!() };
    assert_eq!(table.string(), Some("users"));
    let fields = &block.unwrap().body;
    assert_eq!(fields.len(), 5);
    let (_, role, _) = fields[1].call().unwrap();
    assert_eq!(keyword(role, "default").unwrap().atom(), Some("member"));
    let (name, timestamps, _) = fields[4].call().unwrap();
    assert_eq!(name, "timestamps");
    assert_eq!(keyword(timestamps, "type").unwrap().atom(), Some("utc_datetime"));
}

#[test]
fn reports_unbalanced_source_with_its_line() {
    let error = parse("scope \"/\" do\n  get \"/\", A, :b\n", "router.ex").unwrap_err().to_string();
    assert!(error.starts_with("router.ex:3: expected `end`"), "{error}");
    let error = parse("x = \"open\n", "a.ex").unwrap_err().to_string();
    assert!(error.contains("unterminated string"), "{error}");
}
