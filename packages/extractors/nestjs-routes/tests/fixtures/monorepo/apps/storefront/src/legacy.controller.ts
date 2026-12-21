import { Controller, Get } from '@nestjs/common';
import { prefix } from './routes';

@Controller(prefix('legacy'))
export class LegacyController {
  @Get('items')
  items(): void {}
}
