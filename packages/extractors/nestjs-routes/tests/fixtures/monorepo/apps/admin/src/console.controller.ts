import { Controller, Get, VERSION_NEUTRAL } from '@nestjs/common';

@Controller({ version: VERSION_NEUTRAL })
export class ConsoleController {
  @Get('status')
  status(): string {
    return 'ok';
  }
}
