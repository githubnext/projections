defmodule Projections.RequestTest do
  use ExUnit.Case, async: true

  alias Projections.{JSON, Request, RequestError}

  setup {Projections.Test.Requests, :tmp_dir}

  test "accepts numeric protocol versions equal to zero" do
    for version <- ["0", "0.0", "0e10"] do
      assert %Request{} = Request.read!(~s({"protocolVersion":#{version}}))
    end

    for version <- ["true", "1", "null"] do
      assert_raise RequestError, fn -> Request.read!(~s({"protocolVersion":#{version}})) end
    end
  end

  test "scope matches exact files and directory boundaries", %{tmp_dir: root} do
    names = ["app/lib/a.ex", "app/lib/nested/b.ex", "app/library/c.ex", "app/mix.exs"]
    listing = Path.join(root, "files.json")
    File.write!(listing, JSON.encode!(names))

    request =
      Projections.Test.Requests.request(root)
      |> then(fn request ->
        %{request | json: put_in(request.json, ["repository", "files"], %{"file" => listing})}
      end)
      |> then(fn request ->
        %{request | json: put_in(request.json, ["repository", "project"], "app")}
      end)
      |> then(fn request ->
        %{
          request
          | json: put_in(request.json, ["repository", "scope"], ["app/lib", "app/mix.exs"])
        }
      end)

    assert Request.files(request) == ["lib/a.ex", "lib/nested/b.ex", "mix.exs"]
  end

  test "a glob anchor among the files that hold the subject is absent when none of them matches",
       %{tmp_dir: root} do
    listing = Path.join(root, "files.json")
    File.write!(listing, JSON.encode!(["lib/shop/application.ex", "lib/shop/user.ex"]))

    request = fn ->
      Projections.Test.Requests.request(root)
      |> then(&%{&1 | json: put_in(&1.json, ["repository", "files"], %{"file" => listing})})
    end

    absent = request.()
    refute Request.subject_matches?(absent, "**/lib/**/*.ex", [])
    assert Request.finish(absent, [])["presence"] == "absent"
    assert Request.finish(absent, [])["missingInputs"] == ["**/lib/**/*.ex"]

    present = request.()
    assert Request.subject_matches?(present, "**/lib/**/*.ex", ["lib/shop/user.ex"])
    assert Request.finish(present, [])["presence"] == "present"
  end

  test "an anchor may leave the project, never the repository, and a declared path refuses a backslash",
       %{tmp_dir: root} do
    listing = Path.join(root, "files.json")
    File.write!(listing, JSON.encode!(["web/lib/a.ex", "shared/config/routes.ex"]))

    request = fn scope ->
      Projections.Test.Requests.request(root)
      |> then(&%{&1 | json: put_in(&1.json, ["repository", "files"], %{"file" => listing})})
      |> then(&%{&1 | json: put_in(&1.json, ["repository", "project"], "web")})
      |> then(&%{&1 | json: put_in(&1.json, ["repository", "scope"], scope)})
    end

    scoped = request.(["web", "shared/config"])
    assert Request.subject_exists?(scoped, "../shared/config/routes.ex")
    refute Request.subject_exists?(scoped, "../shared/config/gone.ex")

    error =
      assert_raise ArgumentError, fn ->
        Request.subject_exists?(request.(["web"]), "../shared/config/routes.ex")
      end

    assert error.message ==
             "The anchor \"shared/config/routes.ex\" is outside the declared scope (web); declare it in the definition's scope"

    # One rooted once its leading `./` is dropped is refused.
    assert_raise ArgumentError, fn -> Request.subject_exists?(scoped, ".//lib/a.ex") end
    # So is one with a NUL, even in a step a `..` drops.
    assert_raise ArgumentError, fn -> Request.subject_exists?(scoped, "bad\0/../lib/a.ex") end
    # On Windows a `..` never drops a drive; elsewhere a `:` is a character of a name.
    if match?({:win32, _}, :os.type()) do
      assert_raise ArgumentError, fn -> Request.subject_exists?(scoped, "C:/../lib/a.ex") end
    else
      assert Request.subject_exists?(scoped, "C:/../lib/a.ex")
    end

    # Alternatives are resolved as a single glob anchor is.
    assert Request.subject_matches_any?(scoped, [".//lib/*.ex"])

    # A glob anchor is checked as written before its `.` and `..` steps resolve.
    assert Request.subject_matches?(scoped, "x/../lib/*.ex")

    for pattern <- ["bad\0/../lib/*.ex", "bad\\/../lib/*.ex", "/../lib/*.ex", "../../*.ex"] do
      assert_raise ArgumentError, fn -> Request.subject_matches?(scoped, pattern) end
    end

    assert Request.declared_path(scoped, "../shared/./config//routes.ex") ==
             "../shared/config/routes.ex"

    assert_raise ArgumentError,
                 ~S(Use / to separate the folders of a declared path, not \: lib\a.ex),
                 fn -> Request.declared_path(scoped, "lib\\a.ex") end

    assert_raise Projections.ExtractorInputError, fn ->
      Request.declared_path(scoped, "../../x")
    end
  end

  test "git objects listing ignores replacement trees", %{tmp_dir: root} do
    git = fn args ->
      {output, 0} = System.cmd("git", args, cd: root)
      String.trim(output)
    end

    git.(["init", "-q"])
    File.write!(Path.join(root, "original"), "original")
    git.(["add", "original"])
    tree = git.(["write-tree"])
    git.(["rm", "-q", "--cached", "original"])
    File.write!(Path.join(root, "replacement"), "replacement")
    git.(["add", "replacement"])
    replacement = git.(["write-tree"])
    git.(["replace", tree, replacement])

    request = Projections.Test.Requests.request(root)

    repository = %{
      "mode" => "git-objects",
      "git" => %{"directory" => Path.join(root, ".git"), "tree" => tree}
    }

    request = %{request | json: put_in(request.json, ["repository"], repository)}
    assert Request.files(request) == ["original"]
  end
end
