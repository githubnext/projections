import { Controller, Get, Param, Render, VERSION_NEUTRAL } from '@nestjs/common';

@Controller({ path: 'accounts', host: ':tenant.example.com', version: ['1', VERSION_NEUTRAL] })
export class UsersController {
  @Get(':id')
  @Render('account')
  show(@Param('id') id: string): { id: string } {
    return { id };
  }
}
