import {
  All,
  Controller,
  Get,
  Head,
  Options,
  Post,
  Redirect,
  Search,
  Version,
} from '@nestjs/common';
import { ROUTES } from './routes';

const BASE = 'promotions';

/*
 * Routes in comments aren't routes: @Get('commented')
 */
@Controller(['catalog', 'products'])
export class CatalogController {
  private readonly pattern = /@Post\(['"]/;
  private readonly note = `@Delete(':id') ${'isn\'t'} declared`;

  @Get()
  list(): string[] {
    return []; // @Put('inline-comment')
  }

  @Version('2')
  @Get()
  listV2(): string[] {
    return [];
  }

  @Get([':slug', 'by-slug/:slug'])
  show(): string {
    return '/@Get(\'not-a-route\')/';
  }

  @Search('search')
  search(): string[] {
    return [];
  }

  @All('legacy/*path')
  legacy(): void {}

  @Options()
  options(): void {}

  @Head()
  head(): void {}

  @Get(`plain-template`)
  plain(): void {}

  @Get('docs')
  @Redirect('https://docs.example.com/catalog', 301)
  docs(): void {}

  @Get(ROUTES.featured)
  featured(): void {}

  @Get(`${BASE}/new`)
  promotions(): void {}

  @Get('both')
  @Post('both')
  both(): void {}

  @Get('static')
  static helper(): void {}
}
