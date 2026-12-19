use super::{Expr, scan};

const SOURCE: &str = r#"
import { Controller, Get as Fetch, Post, UseGuards } from '@nestjs/common';
import * as common from '@nestjs/common';
import type { Request } from 'express';
import Default, { Injectable } from './injectable';

@Controller({ path: 'orders', version: ['1', '2'], host: 'api.example.com' })
@UseGuards(AuthGuard('jwt'), RolesGuard)
export class OrdersController {
  private readonly cache = new Map<string, number>()
  static label = 'orders'
  handler = async () => {
    return { ok: true }
  }

  constructor(@Inject(TOKEN) private readonly orders: OrdersService) {}

  @Fetch(':id')
  async findOne(@Param('id', ParseUUIDPipe) id: string, @Query() query: Record<string, number>): Promise<{ id: string }> {
    const route = '@Get(not-this)';
    return this.orders.find(id);
  }

  @common.Post()
  create(@Body() dto: CreateOrderDto): void;
  create(dto: CreateOrderDto) {}

  get count(): number { return 0 }

  @Get([`a`, 'b']) static legacy() {}
}

const app = await NestFactory.create<NestExpressApplication>(AppModule);
app.setGlobalPrefix('api', { exclude: [{ path: 'health', method: RequestMethod.GET }] });
"#;

#[test]
fn a_file_s_imports_classes_methods_and_calls() {
    let scanned = scan(SOURCE).unwrap();
    let imports: Vec<(&str, &str, &str)> = scanned
        .imports
        .iter()
        .map(|import| (import.local.as_str(), import.imported.as_str(), import.source.as_str()))
        .collect();
    assert_eq!(
        imports,
        [
            ("Controller", "Controller", "@nestjs/common"),
            ("Fetch", "Get", "@nestjs/common"),
            ("Post", "Post", "@nestjs/common"),
            ("UseGuards", "UseGuards", "@nestjs/common"),
            ("common", "*", "@nestjs/common"),
            ("Request", "Request", "express"),
            ("Default", "default", "./injectable"),
            ("Injectable", "Injectable", "./injectable"),
        ]
    );

    let [class] = scanned.classes.as_slice() else {
        panic!("{:?}", scanned.classes);
    };
    assert_eq!((class.name.as_str(), class.line), ("OrdersController", 9));
    assert_eq!(class.decorators[1].text, "@UseGuards(AuthGuard('jwt'), RolesGuard)");
    let options = &class.decorators[0].arguments.as_ref().unwrap()[0];
    assert_eq!(options.get("path"), Some(&Expr::Str("orders".into())));
    assert_eq!(
        options.get("version"),
        Some(&Expr::Array(vec![Expr::Str("1".into()), Expr::Str("2".into())]))
    );

    let methods: Vec<(&str, usize, bool)> = class
        .methods
        .iter()
        .map(|method| (method.name.as_str(), method.decorators.len(), method.is_static))
        .collect();
    assert_eq!(
        methods,
        [
            ("constructor", 0, false),
            ("findOne", 1, false),
            ("create", 1, false),
            ("create", 0, false),
            ("count", 0, false),
            ("legacy", 1, true)
        ]
    );
    let find = &class.methods[1];
    assert_eq!(find.line, 19);
    assert_eq!(find.returns.as_deref(), Some("Promise<{ id: string }>"));
    let parameters: Vec<String> = find.parameters.iter().map(|parameter| parameter.written()).collect();
    assert_eq!(
        parameters,
        ["@Param('id', ParseUUIDPipe) id: string", "@Query() query: Record<string, number>"]
    );
    assert_eq!(class.methods[2].decorators[0].name, "common.Post");
    assert_eq!(class.methods[2].returns.as_deref(), Some("void"));

    let calls: Vec<(&str, usize)> = scanned.calls.iter().map(|call| (call.callee.as_str(), call.line)).collect();
    assert_eq!(calls, [("NestFactory.create", 33), ("app.setGlobalPrefix", 34)]);
    let exclude = scanned.calls[1].arguments[1].get("exclude").unwrap();
    assert_eq!(exclude.written(), "[{ path: 'health', method: RequestMethod.GET }]");
}

#[test]
fn computed_arguments_are_kept_as_written() {
    let scanned = scan("@Controller(`${BASE}/orders`)\nclass A {\n  @Get(ROUTES.one) @Post(path(), ...rest) one() {}\n}\n").unwrap();
    let class = &scanned.classes[0];
    assert_eq!(
        class.decorators[0].arguments.as_ref().unwrap()[0],
        Expr::Other("`${BASE}/orders`".into())
    );
    let decorators = &class.methods[0].decorators;
    assert_eq!(decorators[0].arguments.as_ref().unwrap()[0], Expr::Other("ROUTES.one".into()));
    assert_eq!(decorators[1].arguments.as_ref().unwrap()[1], Expr::Other("...rest".into()));
}

#[test]
fn a_class_s_base_is_its_extends_clause_when_that_is_a_name() {
    let scanned = scan("class A<T extends X> extends Base<T> implements I {}\nclass B extends mixin(Base) {}\nclass C {}\n").unwrap();
    let bases: Vec<(Option<&str>, Option<&str>)> = scanned
        .classes
        .iter()
        .map(|class| (class.extends.as_deref(), class.base()))
        .collect();
    assert_eq!(bases, [(Some("Base<T>"), Some("Base")), (Some("mixin(Base)"), None), (None, None)]);
}
